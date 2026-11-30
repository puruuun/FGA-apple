#![allow(dead_code, clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use automata::{
    AutomataError, AutomataResult, Clock, ColorManager, ExitManager, GestureService,
    HighlightColor, Location, OcrService, OcrText, PlatformImpl, PlatformPrefs, RealClicker,
    RealHighlighter, RealImageMatcher, RealScale, RealTransformer, RealWaiter, Region, Screenshot,
    ScreenshotManager, ScreenshotService, ScriptControl, Size, Sleep, StandardAutomataApi,
    TextLineOcrOptions, VisionPattern,
};
use scripts::enums::game_server_enum::GameServer;
use scripts::fgo_automata_api::FgoAutomataApi;
use scripts::fgo_game_area_manager::FgoGameAreaManager;
use scripts::i_image_loader::IImageLoader;
use scripts::i_script_messages::{IScriptMessages, ScriptLog, ScriptNotify};
use scripts::image_loader::{ImageLoader, TemplateAssets};
use scripts::images::Images;
use scripts::locations::api_battle_menu_finder::ApiBattleMenuFinder;
use scripts::locations::attack_screen_locations::AttackScreenLocations;
use scripts::locations::battle_screen_locations::BattleScreenLocations;
use scripts::locations::bond_locations::BondLocations;
use scripts::locations::fp_locations::FPLocations;
use scripts::locations::locations::Locations;
use scripts::locations::lottery_locations::LotteryLocations;
use scripts::locations::master_locations::MasterLocations;
use scripts::locations::quest_item_locations::QuestItemLocations;
use scripts::locations::script_area_transforms::{ScriptAreaTransforms, Transforms};
use scripts::locations::servant_level_locations::ServantLevelLocations;
use scripts::locations::support_screen_locations::SupportScreenLocations;
use scripts::models::battle::battle_state::BattleState;
use scripts::models::command_card::Face;
use scripts::models::skill::Master;
use scripts::modules::auto_choose_target::AutoChooseTarget;
use scripts::modules::card_swap_icon::CardSwapIcon;
use scripts::prefs::i_preferences::IPreferences;
use scripts::prefs::per_server_config_prefs::PerServerConfigPrefs;
use scripts::prefs::pref_maker::PrefStore;
use scripts::prefs::preferences::{Preferences, PrefsCore};
use vision::{CvPattern, GrayImage};

pub const SCREEN_WIDTH: usize = 1280;
pub const SCREEN_HEIGHT: usize = 720;
const SCREENSHOT_NS: u64 = 40_000_000;
const CLICK_NS: u64 = 120_000_000;

pub fn core_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

struct Rule {
    frame: String,
    after_clicks: Option<u32>,
    at_ns: Option<u64>,
}

pub struct Recipe {
    frames: Vec<(String, Vec<String>)>,
    rules: Vec<Rule>,
    pub steps: Vec<String>,
}

impl Recipe {
    pub fn parse(text: &str) -> Recipe {
        let mut frames: Vec<(String, Vec<String>)> = Vec::new();
        let mut rules = Vec::new();
        let mut steps = Vec::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            let words: Vec<&str> = line.split(' ').collect();
            match words[0] {
                "screen" => {
                    assert_eq!(words[1].parse::<usize>().unwrap(), SCREEN_WIDTH);
                    assert_eq!(words[2].parse::<usize>().unwrap(), SCREEN_HEIGHT);
                }
                "server" => assert_eq!(words[1], "Kr"),
                "frame" => frames.push((words[1].to_string(), vec![line.to_string()])),
                "fill" | "noise" | "paste" => frames.last_mut().unwrap().1.push(line.to_string()),
                "show" => rules.push(match words[2] {
                    "after" => Rule {
                        frame: words[1].to_string(),
                        after_clicks: Some(words[4].parse().unwrap()),
                        at_ns: None,
                    },
                    "at" => Rule {
                        frame: words[1].to_string(),
                        after_clicks: None,
                        at_ns: Some(words[3].parse::<u64>().unwrap() * 1_000_000),
                    },
                    other => panic!("rule {other}"),
                }),
                "step" => steps.push(line.trim_start_matches("step ").to_string()),
                other => panic!("recipe line {other}"),
            }
        }
        Recipe {
            frames,
            rules,
            steps,
        }
    }
}

struct Xorshift64(i64);

impl Xorshift64 {
    fn new(seed: i64) -> Self {
        Xorshift64(if seed == 0 {
            0x2545_F491_4F6C_DD1D
        } else {
            seed
        })
    }

    fn next_long(&mut self) -> i64 {
        let mut s = self.0;
        s ^= ((s as u64) >> 12) as i64;
        s ^= s << 25;
        s ^= ((s as u64) >> 27) as i64;
        self.0 = s;
        s.wrapping_mul(2_685_821_657_736_338_717)
    }

    fn next_int(&mut self, bound: i64) -> i64 {
        (((self.next_long() as u64) >> 33) as i64) % bound
    }
}

fn read_gray(path: &Path) -> GrayImage {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    assert_eq!(
        info.color_type,
        png::ColorType::Grayscale,
        "{}",
        path.display()
    );
    assert_eq!(info.bit_depth, png::BitDepth::Eight, "{}", path.display());
    data.truncate(info.buffer_size());
    GrayImage::new(info.width as usize, info.height as usize, data).unwrap()
}

pub struct HarnessAssets {
    root: PathBuf,
}

impl TemplateAssets for HarnessAssets {
    type Pattern = VisionPattern;

    fn list(&self, dir: &str) -> Option<Vec<String>> {
        let entries = fs::read_dir(self.root.join(dir)).ok()?;
        Some(
            entries
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|name| !name.ends_with(".mask.png"))
                .collect(),
        )
    }

    fn open(
        &self,
        path: &str,
        _is_color: bool,
        tag: &str,
        masked: bool,
    ) -> AutomataResult<VisionPattern> {
        let file = self.root.join(path);
        if !file.is_file() {
            return Err(AutomataError::Platform(format!("no template {path}")));
        }
        let image = read_gray(&file);
        let pattern = if masked {
            let mask_path = self
                .root
                .join(path.trim_end_matches(".png").to_string() + ".mask.png");
            CvPattern::with_mask(image, read_gray(&mask_path))?
        } else {
            CvPattern::new(image)
        };
        Ok(VisionPattern::new(pattern, tag))
    }
}

pub type Loader = ImageLoader<HarnessAssets>;

pub struct Host {
    recipe: Recipe,
    images: &'static Loader,
    prefs: &'static Preferences,
    now: Cell<u64>,
    clicks: Cell<u32>,
    trace: RefCell<Vec<String>>,
    frames: RefCell<HashMap<String, VisionPattern>>,
}

fn image_by_name(name: &str) -> Images {
    *Images::ENTRIES
        .iter()
        .find(|image| format!("{image:?}") == name)
        .unwrap_or_else(|| panic!("image {name}"))
}

impl Host {
    pub fn record(&self, event: &str) {
        self.trace
            .borrow_mut()
            .push(format!("{} {event}", self.now.get()));
    }

    pub fn push(&self, line: String) {
        self.trace.borrow_mut().push(line);
    }

    fn current_frame(&self) -> String {
        let mut frame = self.recipe.frames[0].0.clone();
        for rule in &self.recipe.rules {
            let fired = rule.after_clicks.is_some_and(|n| self.clicks.get() >= n)
                || rule.at_ns.is_some_and(|t| self.now.get() >= t);
            if fired {
                frame.clone_from(&rule.frame);
            }
        }
        frame
    }

    fn compose(&self, name: &str) -> AutomataResult<VisionPattern> {
        if let Some(found) = self.frames.borrow().get(name) {
            return Ok(found.clone());
        }
        let ops = &self
            .recipe
            .frames
            .iter()
            .find(|(n, _)| n == name)
            .unwrap()
            .1;
        let header: Vec<&str> = ops[0].split(' ').collect();
        let mut pixels = vec![header[2].parse::<u8>().unwrap(); SCREEN_WIDTH * SCREEN_HEIGHT];
        for op in &ops[1..] {
            let w: Vec<&str> = op.split(' ').collect();
            let n = |i: usize| w[i].parse::<i64>().unwrap();
            match w[0] {
                "fill" => {
                    for y in n(2)..n(2) + n(4) {
                        for x in n(1)..n(1) + n(3) {
                            pixels[y as usize * SCREEN_WIDTH + x as usize] = n(5) as u8;
                        }
                    }
                }
                "noise" => {
                    let (lo, hi) = (n(5), n(6));
                    let mut random = Xorshift64::new(n(7));
                    for y in n(2)..n(2) + n(4) {
                        for x in n(1)..n(1) + n(3) {
                            pixels[y as usize * SCREEN_WIDTH + x as usize] =
                                (lo + random.next_int(hi - lo + 1)) as u8;
                        }
                    }
                }
                "paste" => {
                    let template = self.images.get(image_by_name(w[3]), None)?;
                    let image = template.pattern().image();
                    let mask = template.pattern().mask();
                    for ty in 0..image.height() {
                        for tx in 0..image.width() {
                            let index = ty * image.width() + tx;
                            if mask.is_none_or(|m| m.pixels()[index] != 0) {
                                let x = n(1) as usize + tx;
                                let y = n(2) as usize + ty;
                                pixels[y * SCREEN_WIDTH + x] = image.pixels()[index];
                            }
                        }
                    }
                }
                other => panic!("op {other}"),
            }
        }
        let frame = VisionPattern::new(
            CvPattern::new(GrayImage::new(SCREEN_WIDTH, SCREEN_HEIGHT, pixels)?),
            &format!("harness-{name}"),
        );
        self.frames
            .borrow_mut()
            .insert(name.to_string(), frame.clone());
        Ok(frame)
    }
}

impl ScreenshotService<VisionPattern> for Host {
    fn take_screenshot(&self) -> AutomataResult<Screenshot<'_, VisionPattern>> {
        let name = self.current_frame();
        let frame = self.compose(&name)?;
        self.record(&format!("screenshot {name}"));
        self.now.set(self.now.get() + SCREENSHOT_NS);
        Ok(Screenshot::Owned(frame))
    }
}

impl GestureService for Host {
    fn swipe(&self, _start: Location, _end: Location) -> AutomataResult<()> {
        Err(AutomataError::Unsupported("swipe"))
    }

    fn scroll(&self, _start: Location, _end: Location) -> AutomataResult<()> {
        Err(AutomataError::Unsupported("scroll"))
    }

    fn click(&self, at: Location, times: i32) -> AutomataResult<()> {
        self.record(&format!("click {},{} x{times}", at.x, at.y));
        self.now.set(self.now.get() + CLICK_NS);
        self.clicks.set(self.clicks.get() + 1);
        Ok(())
    }
}

impl Clock for Host {
    fn now(&self) -> Duration {
        Duration::from_nanos(self.now.get())
    }

    fn sleep(&self, duration: Duration) -> AutomataResult<Sleep> {
        let nanos = u64::try_from(duration.as_nanos()).unwrap();
        self.record(&format!("sleep {nanos}"));
        self.now.set(self.now.get() + nanos);
        Ok(Sleep::Elapsed)
    }
}

impl ScriptControl for Host {
    fn is_exit_requested(&self) -> bool {
        false
    }

    fn is_paused(&self) -> bool {
        false
    }

    fn wait_while_paused(&self) -> AutomataResult<()> {
        Ok(())
    }
}

impl PlatformImpl<VisionPattern> for Host {
    fn window_region(&self) -> Region {
        Region::new(0, 0, SCREEN_WIDTH as i32, SCREEN_HEIGHT as i32).unwrap()
    }

    fn can_long_swipe(&self) -> bool {
        true
    }

    fn prefs(&self) -> &dyn PlatformPrefs {
        self.prefs.platform_prefs()
    }

    fn get_resizable_blank_pattern(&self) -> AutomataResult<VisionPattern> {
        VisionPattern::blank()
    }

    fn highlight(
        &self,
        _region: Region,
        _duration: Duration,
        _color: HighlightColor,
    ) -> AutomataResult<()> {
        Ok(())
    }
}

impl OcrService<VisionPattern> for Host {
    fn detect_text(&self, _pattern: &VisionPattern) -> AutomataResult<String> {
        Err(AutomataError::Unsupported("ocr"))
    }

    fn detect_text_line(
        &self,
        _pattern: &VisionPattern,
        _options: &TextLineOcrOptions,
    ) -> AutomataResult<OcrText> {
        Err(AutomataError::Unsupported("ocr"))
    }
}

pub struct Messages {
    host: &'static Host,
}

fn variant_name(debug: String) -> String {
    debug
        .split(['(', ' ', '{'])
        .next()
        .unwrap_or_default()
        .to_string()
}

impl IScriptMessages for Messages {
    fn notify(&self, action: ScriptNotify) {
        self.host
            .record(&format!("notify {}", variant_name(format!("{action:?}"))));
    }

    fn log(&self, item: ScriptLog) {
        self.host
            .record(&format!("log {}", variant_name(format!("{item:?}"))));
    }
}

struct HostClock(&'static Host);

impl Clock for HostClock {
    fn now(&self) -> Duration {
        self.0.now()
    }

    fn sleep(&self, duration: Duration) -> AutomataResult<Sleep> {
        self.0.sleep(duration)
    }
}

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

pub type Api = StandardAutomataApi<'static, VisionPattern>;

pub struct Harness {
    pub host: &'static Host,
    pub fgo: FgoAutomataApi<'static, Api>,
    pub state: BattleState<VisionPattern>,
}

pub fn build(recipe_text: &str) -> Harness {
    let color: &'static ColorManager = leak(ColorManager::new());
    let images: &'static Loader = leak(ImageLoader::new(
        HarnessAssets {
            root: core_dir().join("testdata/synthetic/harness"),
        },
        || GameServer::Kr,
        move || color.is_color(),
    ));
    let prefs: &'static Preferences = leak(Preferences::new(
        PrefsCore::from_store(&PrefStore::new()),
        GameServer::Kr,
        PerServerConfigPrefs::default(),
    ));
    let host: &'static Host = leak(Host {
        recipe: Recipe::parse(recipe_text),
        images,
        prefs,
        now: Cell::new(0),
        clicks: Cell::new(0),
        trace: RefCell::new(Vec::new()),
        frames: RefCell::new(HashMap::new()),
    });
    let game_area = leak(
        FgoGameAreaManager::new(
            Size::new(SCREEN_WIDTH as i32, SCREEN_HEIGHT as i32).unwrap(),
            Location::default,
        )
        .unwrap(),
    );
    let scale = leak(RealScale::new(game_area));
    let transform = leak(RealTransformer::new(game_area, scale));
    let exit_manager = leak(ExitManager::new(host, host));
    let screenshot_manager = leak(ScreenshotManager::new(game_area, host, scale));
    let highlight = leak(RealHighlighter::new(exit_manager, host, transform));
    let wait = leak(RealWaiter::new(host, exit_manager));
    let click = leak(RealClicker::new(host, exit_manager, transform));
    let matcher = leak(RealImageMatcher::new(
        exit_manager,
        screenshot_manager,
        host,
        wait,
        highlight,
        transform,
        host,
    ));
    let api: &'static Api = leak(StandardAutomataApi::new(
        screenshot_manager,
        highlight,
        click,
        matcher,
        transform,
        color,
        wait,
        host,
    ));
    let messages: &'static Messages = leak(Messages { host });
    let transforms: Transforms =
        Arc::new(ScriptAreaTransforms::new(scale, game_area, GameServer::Kr, true).unwrap());
    let master = MasterLocations::new(
        transforms.clone(),
        Box::new(ApiBattleMenuFinder::new(api, images, messages)),
    )
    .unwrap();
    let locations: &'static Locations = leak(
        Locations::new(
            transforms.clone(),
            FPLocations::new(transforms.clone()).unwrap(),
            LotteryLocations::new(transforms.clone()).unwrap(),
            SupportScreenLocations::new(transforms.clone()).unwrap(),
            AttackScreenLocations::new(transforms.clone()),
            BattleScreenLocations::new(transforms.clone(), master).unwrap(),
            ServantLevelLocations::new(transforms.clone()).unwrap(),
            QuestItemLocations::new(transforms.clone()).unwrap(),
            BondLocations::new(transforms.clone()).unwrap(),
        )
        .unwrap(),
    );
    let fgo = FgoAutomataApi::new(api, prefs, images, locations, messages);
    let state = BattleState::new(Rc::new(HostClock(host)));
    Harness { host, fgo, state }
}

fn face(name: &str) -> Face {
    Face::LIST["ABCDE".find(name).unwrap()]
}

fn master(name: &str) -> Master {
    match name {
        "A" => Master::A,
        "B" => Master::B,
        _ => Master::C,
    }
}

fn run_step(h: &mut Harness, step: &str) -> Result<String, String> {
    let w: Vec<&str> = step.split(' ').collect();
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let master_locations = &h.fgo.locations.battle.master;
    Ok(match w[0] {
        "choose" => {
            AutoChooseTarget::new()
                .choose(&h.fgo, &mut h.state)
                .map_err(|e| err(&e))?;
            h.state
                .chosen_target()
                .map_or("-".to_string(), |t| t.auto_skill_code().to_string())
        }
        "swapPresent" => CardSwapIcon::new()
            .is_present(&h.fgo, face(w[1]))
            .map_err(|e| err(&e))?
            .to_string(),
        "swapScore" => format!(
            "{:?}",
            CardSwapIcon::new()
                .score(&h.fgo, face(w[1]))
                .map_err(|e| err(&e))?
        ),
        "locateMaster" => {
            let l = master_locations
                .locate_master(master(w[1]))
                .map_err(|e| err(&e))?;
            format!("{},{}", l.x, l.y)
        }
        "stageCountRegion" => {
            let r = master_locations.stage_count_region().map_err(|e| err(&e))?;
            format!("{},{},{},{}", r.x(), r.y(), r.width(), r.height())
        }
        "masterSkillOpenClick" => {
            let l = master_locations
                .master_skill_open_click()
                .map_err(|e| err(&e))?;
            format!("{},{}", l.x, l.y)
        }
        other => panic!("step {other}"),
    })
}

pub fn run(recipe_text: &str) -> Vec<String> {
    let mut h = build(recipe_text);
    let steps = h.host.recipe.steps.clone();
    let mut ending = "= end".to_string();
    for step in steps {
        match run_step(&mut h, &step) {
            Ok(value) => h.host.push(format!("= {step} {value}")),
            Err(error) => {
                ending = format!("= error {error}");
                break;
            }
        }
    }
    h.host.push(ending);
    h.host.trace.borrow().clone()
}

pub fn scenario(name: &str) -> (String, Vec<String>) {
    let dir = core_dir().join("testdata/traces/harness");
    let recipe = fs::read_to_string(dir.join(format!("{name}.recipe")))
        .unwrap()
        .replace("\r\n", "\n");
    let expected = fs::read_to_string(dir.join(format!("{name}.txt")))
        .unwrap()
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_string)
        .collect();
    (recipe, expected)
}

pub fn frame_hashes(recipe_text: &str) -> Vec<String> {
    let h = build(recipe_text);
    h.host
        .recipe
        .frames
        .iter()
        .map(|(name, _)| {
            let frame = h.host.compose(name).unwrap();
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for byte in frame.pattern().image().pixels() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
            format!("{name} {hash:x}")
        })
        .collect()
}

pub fn expected_hashes(name: &str) -> Vec<String> {
    fs::read_to_string(core_dir().join(format!("testdata/traces/harness/{name}.frames")))
        .unwrap()
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_string)
        .collect()
}

pub const SCORE_TOLERANCE: f64 = 0.01;

pub fn differences(expected: &[String], actual: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    if expected.len() != actual.len() {
        found.push(format!("length {} != {}", expected.len(), actual.len()));
    }
    for (index, (e, a)) in expected.iter().zip(actual).enumerate() {
        if e == a {
            continue;
        }
        let score = |line: &str| {
            line.strip_prefix("= swapScore ")
                .and_then(|rest| rest.split_once(' '))
                .map(|(face, value)| (face.to_string(), value.parse::<f64>().unwrap()))
        };
        if let (Some((fe, ve)), Some((fa, va))) = (score(e), score(a))
            && fe == fa
            && (ve - va).abs() <= SCORE_TOLERANCE
        {
            continue;
        }
        found.push(format!("line {}: kotlin {e:?} rust {a:?}", index + 1));
    }
    found
}
