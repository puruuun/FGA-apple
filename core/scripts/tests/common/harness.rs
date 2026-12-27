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
    AutomataApi, AutomataError, AutomataResult, Clock, ColorManager, ExitManager, GestureService,
    HighlightColor, Location, Match, OcrService, OcrText, Pattern, PlatformImpl, PlatformPrefs,
    RealClicker, RealHighlighter, RealImageMatcher, RealScale, RealSwiper, RealTransformer,
    RealWaiter, Region, Scale, Screenshot, ScreenshotManager, ScreenshotService, ScriptControl,
    Size, Sleep, StandardAutomataApi, Swiper, TextLineOcrOptions, Transformer, VisionPattern,
};
use scripts::entrypoints::auto_battle::{AutoBattle, AutoBattleExit, is_in_support};
use scripts::enums::game_server_enum::GameServer;
use scripts::enums::refill_resource_enum::RefillResourceEnum;
use scripts::enums::support_class::SupportClass;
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
use scripts::locations::master_locations::{BattleMenuFinder, MasterLocations};
use scripts::locations::quest_item_locations::QuestItemLocations;
use scripts::locations::script_area_transforms::{ScriptAreaTransforms, Transforms};
use scripts::locations::servant_level_locations::ServantLevelLocations;
use scripts::locations::support_screen_locations::SupportScreenLocations;
use scripts::models::battle::battle_state::BattleState;
use scripts::models::command_card::Face;
use scripts::models::field_slot::FieldSlot;
use scripts::models::np_usage::NPUsage;
use scripts::models::order_change_member::{Starting, Sub};
use scripts::models::parsed_card::ParsedCard;
use scripts::models::servant_target::ServantTarget;
use scripts::models::skill::Master;
use scripts::models::team_slot::TeamSlot;
use scripts::modules::apply_brave_chains::ApplyBraveChains;
use scripts::modules::auto_choose_target::AutoChooseTarget;
use scripts::modules::auto_skill::AutoSkill;
use scripts::modules::battle::Battle;
use scripts::modules::battle_execution::BattleExecution;
use scripts::modules::capture_battle_tracker::CaptureBattleTracker;
use scripts::modules::card::{Card, CardContext};
use scripts::modules::card_parser::CardParser;
use scripts::modules::card_swap_icon::CardSwapIcon;
use scripts::modules::caster::{Caster, CasterOps, DEFAULT_ANIMATION_TIMEOUT};
use scripts::modules::ce_drops_tracker::CEDropsTracker;
use scripts::modules::command_hand::CommandHand;
use scripts::modules::command_start_gate::CommandStartGate;
use scripts::modules::connection_retry::ConnectionRetry;
use scripts::modules::mission_popup_clear::MissionPopupClear;
use scripts::modules::quest_launch::QuestLaunch;
use scripts::modules::refill::Refill;
use scripts::modules::servant_tracker::ServantTracker;
use scripts::modules::shuffle_until::{BattleHand, ShuffleUntil};
use scripts::modules::skill_spam::SkillSpam;
use scripts::modules::stage_tracker::StageTracker;
use scripts::modules::support::Support;
use scripts::modules::support_class_picker::SupportClassPicker;
use scripts::modules::support_screen::{RealSupportScreen, SupportScreen};
use scripts::modules::support_screen_refresher::SupportScreenRefresher;
use scripts::modules::support_selection_loop::SupportSelectionLoop;
use scripts::modules::turn_limit_retreat::TurnLimitRetreat;
use scripts::modules::unsupported_settings::{SupportedConfig, SupportedRun};
use scripts::modules::withdraw::Withdraw;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::prefs::i_preferences::IPreferences;
use scripts::prefs::per_server_config_prefs::PerServerConfigPrefs;
use scripts::prefs::preferences::{Preferences, PrefsCore};
use scripts::script_error::{ScriptError, ScriptResult};
use scripts::support_selection::ce_selection::CESelection;
use scripts::support_selection::first_support_selection::FirstSupportSelection;
use scripts::support_selection::friend_selection::FriendSelection;
use scripts::support_selection::manual_support_selection::ManualSupportSelection;
use scripts::support_selection::preferred_support_selection::PreferredSupportSelection;
use scripts::support_selection::servant_selection::ServantSelection;
use scripts::support_selection::support_bounds_finder::{SupportBounds, SupportBoundsFinder};
use scripts::support_selection::support_friend_checker::SupportFriendChecker;
use scripts::support_selection::support_selection_grand_checker::SupportSelectionGrandChecker;
use scripts::support_selection::support_selection_provider::SupportSelectionProvider;
use scripts::support_selection::support_selection_star_checker::SupportSelectionStarChecker;
use scripts::support_selection::support_skill_level_reader::SupportSkillLevelReader;
use vision::{CvPattern, GrayImage};

const SCREENSHOT_NS: u64 = 40_000_000;
const CLICK_NS: u64 = 120_000_000;
const SWIPE_NS: u64 = 400_000_000;
const MAX_VIRTUAL_NS: u64 = 600_000_000_000;
pub const TIE_BAND: f64 = 1e-5;
pub const SCORE_TOLERANCE: f64 = 0.01;
const CANDIDATE_SIMILARITY: f64 = 0.5;
const CANDIDATES: usize = 3;
const BOUNDS_CANDIDATES: usize = 6;

pub fn core_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

struct Rule {
    frame: String,
    after_clicks: Option<u32>,
    at_ns: Option<u64>,
    after_swipes: Option<u32>,
}

pub struct Recipe {
    pub screen: (i32, i32),
    frames: Vec<(String, Vec<String>)>,
    rules: Vec<Rule>,
    pub steps: Vec<String>,
    prefs: Vec<(String, serde_json::Value)>,
    config: Vec<(String, serde_json::Value)>,
    per_server: Vec<(String, serde_json::Value)>,
    pub exit_at: Option<u64>,
    pub stop_after_at: Option<u64>,
    pub screenshot_fails_at: Option<u64>,
    pub tap_fails: Option<u32>,
    pub server: GameServer,
    click_costs: Vec<(Location, u64)>,
}

impl Recipe {
    pub fn parse(text: &str) -> Recipe {
        let mut frames: Vec<(String, Vec<String>)> = Vec::new();
        let mut rules = Vec::new();
        let mut steps = Vec::new();
        let mut prefs = Vec::new();
        let mut config = Vec::new();
        let mut per_server = Vec::new();
        let mut exit_at = None;
        let mut stop_after_at = None;
        let mut screenshot_fails_at = None;
        let mut tap_fails = None;
        let mut click_costs = Vec::new();
        let mut server = GameServer::Kr;
        let mut screen = None;
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            let words: Vec<&str> = line.split(' ').collect();
            match words[0] {
                "screen" => {
                    screen = Some((words[1].parse().unwrap(), words[2].parse().unwrap()));
                }
                "server" => {
                    let name = words[1..].join(" ");
                    server = scripts::enums::game_server_enum::GameServers::deserialize(&name)
                        .unwrap_or_else(|| panic!("server {name}"));
                }
                "pref" => prefs.push((
                    words[1].to_string(),
                    serde_json::from_str(words[2]).unwrap(),
                )),
                "config" => config.push((
                    words[1].to_string(),
                    serde_json::from_str(
                        line.split_once(' ').unwrap().1.split_once(' ').unwrap().1,
                    )
                    .unwrap(),
                )),
                "perServer" => per_server.push((
                    words[1].to_string(),
                    serde_json::from_str(words[2]).unwrap(),
                )),
                "exit" => {
                    assert_eq!(words[1], "at");
                    exit_at = Some(words[2].parse::<u64>().unwrap() * 1_000_000);
                }
                "stopAfterThisRun" => {
                    assert_eq!(words[1], "at");
                    stop_after_at = Some(words[2].parse::<u64>().unwrap() * 1_000_000);
                }
                "frame" => frames.push((words[1].to_string(), vec![line.to_string()])),
                "tapFails" => tap_fails = Some(words[1].parse::<u32>().unwrap()),
                "clickCost" => click_costs.push((
                    Location::new(words[1].parse().unwrap(), words[2].parse().unwrap()),
                    words[3].parse::<u64>().unwrap() * 1_000_000,
                )),
                "fill" | "noise" | "paste" | "pasteSupport" | "pasteShift" => {
                    frames.last_mut().unwrap().1.push(line.to_string())
                }
                "show" => rules.push(match words[2] {
                    "after" if words[3] == "swipe" => Rule {
                        frame: words[1].to_string(),
                        after_clicks: None,
                        at_ns: None,
                        after_swipes: Some(words[4].parse().unwrap()),
                    },
                    "after" => Rule {
                        frame: words[1].to_string(),
                        after_clicks: Some(words[4].parse().unwrap()),
                        at_ns: None,
                        after_swipes: None,
                    },
                    "at" => Rule {
                        frame: words[1].to_string(),
                        after_clicks: None,
                        at_ns: Some(words[3].parse::<u64>().unwrap() * 1_000_000),
                        after_swipes: None,
                    },
                    other => panic!("rule {other}"),
                }),
                "step" => steps.push(line.trim_start_matches("step ").to_string()),
                "candidates" => assert!(matches!(words[1], "menu" | "close" | "bounds")),
                "screenshotFails" => {
                    assert_eq!(words[1], "at");
                    screenshot_fails_at = Some(words[2].parse::<u64>().unwrap() * 1_000_000);
                }
                other => panic!("recipe line {other}"),
            }
        }
        Recipe {
            screen: screen.expect("screen"),
            frames,
            rules,
            steps,
            prefs,
            config,
            per_server,
            exit_at,
            stop_after_at,
            screenshot_fails_at,
            tap_fails,
            server,
            click_costs,
        }
    }

    pub fn frame_names(&self) -> Vec<String> {
        self.frames.iter().map(|(name, _)| name.clone()).collect()
    }

    pub fn battle_config(&self) -> BattleConfig {
        let json: serde_json::Map<String, serde_json::Value> = self
            .config
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        BattleConfig::from_store(
            "",
            &BattleConfigFile::decode(&serde_json::Value::Object(json).to_string()).unwrap(),
        )
    }

    fn preferences(&self) -> Preferences {
        let json: serde_json::Map<String, serde_json::Value> = self
            .prefs
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let store = BattleConfigFile::decode_with(
            &serde_json::Value::Object(json).to_string(),
            PrefsCore::pref_types(),
        )
        .unwrap();
        let mut per_server = PerServerConfigPrefs::default();
        for (key, value) in &self.per_server {
            match key.as_str() {
                "should_limit_runs" => per_server.should_limit_runs = value.as_bool().unwrap(),
                "limit_runs" => {
                    per_server.limit_runs = value.as_str().unwrap().parse().unwrap();
                }
                "refill_resource_x" => {
                    per_server.resources = value
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|name| RefillResourceEnum::from_name(name.as_str().unwrap()).unwrap())
                        .collect();
                }
                "selected_apple" => {
                    per_server.selected_apple =
                        RefillResourceEnum::from_name(value.as_str().unwrap()).unwrap();
                }
                "copperApple" => {
                    per_server.copper_apple = value.as_str().unwrap().parse().unwrap();
                }
                "goldApple" => {
                    per_server.gold_apple = value.as_str().unwrap().parse().unwrap();
                }
                "should_limit_mats" => per_server.should_limit_mats = value.as_bool().unwrap(),
                "quest_use_teapot" => per_server.use_teapot = value.as_bool().unwrap(),
                "quest_use_storm_pod" => per_server.use_storm_pod = value.as_bool().unwrap(),
                "should_limit_ces" => per_server.should_limit_ces = value.as_bool().unwrap(),
                "limit_ces" => per_server.limit_ces = value.as_str().unwrap().parse().unwrap(),
                "wait_for_ap_regeneration" => {
                    per_server.wait_for_ap_regen = value.as_bool().unwrap();
                }
                other => panic!("perServer {other}"),
            }
        }
        Preferences::new(PrefsCore::from_store(&store), self.server, per_server)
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
    opened: Rc<RefCell<Vec<String>>>,
}

impl HarnessAssets {
    pub fn at(root: PathBuf) -> Self {
        Self {
            root,
            opened: Rc::new(RefCell::new(Vec::new())),
        }
    }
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
        self.opened.borrow_mut().push(path.to_string());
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

    fn support_files(
        &self,
        kind: scripts::support_image_kind::SupportImageKind,
        name: &str,
    ) -> AutomataResult<Vec<String>> {
        let kind_dir = match kind {
            scripts::support_image_kind::SupportImageKind::Servant => "servant",
            scripts::support_image_kind::SupportImageKind::CE => "ce",
            scripts::support_image_kind::SupportImageKind::Friend => "friend",
            scripts::support_image_kind::SupportImageKind::NoblePhantasm => "np",
        };
        let relative = format!("support/{kind_dir}/{name}");
        let target = self.root.join(&relative);
        if target.is_dir() {
            let mut names: Vec<String> = fs::read_dir(&target)
                .map_err(|e| AutomataError::Platform(e.to_string()))?
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| n.to_lowercase().ends_with(".png"))
                .collect();
            names.sort();
            Ok(names
                .into_iter()
                .map(|n| format!("{relative}/{n}"))
                .collect())
        } else if target.is_file() {
            Ok(vec![relative])
        } else {
            Ok(Vec::new())
        }
    }

    fn open_support(
        &self,
        path: &str,
        _is_color: bool,
        tag: &str,
    ) -> AutomataResult<VisionPattern> {
        Ok(VisionPattern::new(
            CvPattern::new(read_gray(&self.root.join(path))),
            tag,
        ))
    }
}

pub type Loader = ImageLoader<HarnessAssets>;

pub struct Host {
    pub recipe: Recipe,
    pub frame: (usize, usize),
    pub color: Rc<ColorManager>,
    pub images: Loader,
    pub prefs: Preferences,
    now: Cell<u64>,
    clicks: Cell<u32>,
    swipes: Cell<u32>,
    trace: RefCell<Vec<String>>,
    frames: RefCell<HashMap<String, VisionPattern>>,
    pub fail_screenshots: Cell<bool>,
    pub exit_requested: Cell<bool>,
    pub screenshots: Cell<u32>,
    stop_after_fired: Cell<bool>,
    screenshot_failed: Cell<bool>,
    pub notified: RefCell<Vec<(u64, String)>>,
    pub opened: Rc<RefCell<Vec<String>>>,
}

fn paste_template(pixels: &mut [u8], stride: usize, x: usize, y: usize, template: &VisionPattern) {
    let image = template.pattern().image();
    let mask = template.pattern().mask();
    for ty in 0..image.height() {
        for tx in 0..image.width() {
            let index = ty * image.width() + tx;
            if mask.is_none_or(|m| m.pixels()[index] != 0) {
                pixels[(y + ty) * stride + x + tx] = image.pixels()[index];
            }
        }
    }
}

fn game_area(screen: (i32, i32)) -> FgoGameAreaManager {
    FgoGameAreaManager::new(Size::new(screen.0, screen.1).unwrap(), Location::default).unwrap()
}

pub fn frame_size(screen: (i32, i32)) -> (usize, usize) {
    let area = game_area(screen);
    let ratio = RealScale::new(&area).screen_to_image().unwrap_or(1.0);
    (
        (f64::from(screen.0) * ratio).round() as usize,
        (f64::from(screen.1) * ratio).round() as usize,
    )
}

fn image_by_name(name: &str) -> Images {
    *Images::ENTRIES
        .iter()
        .find(|image| format!("{image:?}") == name)
        .unwrap_or_else(|| panic!("image {name}"))
}

impl Host {
    pub fn new(recipe_text: &str) -> Rc<Host> {
        let recipe = Recipe::parse(recipe_text);
        let server = recipe.server;
        let prefs = recipe.preferences();
        let color = Rc::new(ColorManager::new());
        let for_loader = Rc::clone(&color);
        let assets = HarnessAssets::at(core_dir().join("testdata/synthetic/harness"));
        let opened = Rc::clone(&assets.opened);
        let images = ImageLoader::new(assets, move || server, move || for_loader.is_color());
        let frame = frame_size(recipe.screen);
        Rc::new(Host {
            recipe,
            frame,
            color,
            images,
            prefs,
            now: Cell::new(0),
            clicks: Cell::new(0),
            swipes: Cell::new(0),
            trace: RefCell::new(Vec::new()),
            frames: RefCell::new(HashMap::new()),
            fail_screenshots: Cell::new(false),
            exit_requested: Cell::new(false),
            screenshots: Cell::new(0),
            stop_after_fired: Cell::new(false),
            screenshot_failed: Cell::new(false),
            notified: RefCell::new(Vec::new()),
            opened,
        })
    }

    pub fn record(&self, event: &str) {
        self.trace
            .borrow_mut()
            .push(format!("{} {event}", self.now.get()));
    }

    pub fn push(&self, line: String) {
        self.trace.borrow_mut().push(line);
    }

    pub fn idle(&self, nanos: u64) {
        self.advance(nanos);
    }

    fn advance(&self, nanos: u64) {
        self.now.set(self.now.get() + nanos);
        assert!(
            self.now.get() <= MAX_VIRTUAL_NS,
            "virtual time passed {MAX_VIRTUAL_NS} ns"
        );
        if let Some(at) = self.recipe.stop_after_at
            && !self.stop_after_fired.get()
            && self.now.get() >= at
        {
            self.stop_after_fired.set(true);
            self.prefs.stop_after_this_run_switch().set(true);
        }
    }

    pub fn trace(&self) -> Vec<String> {
        self.trace.borrow().clone()
    }

    fn current_frame(&self) -> String {
        let mut frame = self.recipe.frames[0].0.clone();
        for rule in &self.recipe.rules {
            let fired = rule.after_clicks.is_some_and(|n| self.clicks.get() >= n)
                || rule.at_ns.is_some_and(|t| self.now.get() >= t)
                || rule.after_swipes.is_some_and(|n| self.swipes.get() >= n);
            if fired {
                frame.clone_from(&rule.frame);
            }
        }
        frame
    }

    pub fn compose(&self, name: &str) -> AutomataResult<VisionPattern> {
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
        let (width, height) = self.frame;
        let mut pixels = vec![header[2].parse::<u8>().unwrap(); width * height];
        for op in &ops[1..] {
            let w: Vec<&str> = op.split(' ').collect();
            let n = |i: usize| w[i].parse::<i64>().unwrap();
            match w[0] {
                "fill" => {
                    for y in n(2)..n(2) + n(4) {
                        for x in n(1)..n(1) + n(3) {
                            pixels[y as usize * width + x as usize] = n(5) as u8;
                        }
                    }
                }
                "noise" => {
                    let (lo, hi) = (n(5), n(6));
                    let mut random = Xorshift64::new(n(7));
                    for y in n(2)..n(2) + n(4) {
                        for x in n(1)..n(1) + n(3) {
                            pixels[y as usize * width + x as usize] =
                                (lo + random.next_int(hi - lo + 1)) as u8;
                        }
                    }
                }
                "paste" => {
                    let server = (w.len() > 4).then(|| {
                        assert_eq!(w[4], "En");
                        scripts::enums::game_server_enum::GameServers::DEFAULT
                    });
                    let template = self.images.get(image_by_name(w[3]), server)?;
                    paste_template(&mut pixels, width, n(1) as usize, n(2) as usize, &template);
                }
                "pasteShift" => {
                    let template = self.images.get(image_by_name(w[3]), None)?;
                    let mut a = pixels.clone();
                    paste_template(&mut a, width, n(1) as usize, n(2) as usize, &template);
                    let mut b = pixels.clone();
                    paste_template(&mut b, width, n(1) as usize + 1, n(2) as usize, &template);
                    let p = n(4) as u32;
                    for (i, pixel) in pixels.iter_mut().enumerate() {
                        let mixed = ((100 - p) * u32::from(a[i]) + p * u32::from(b[i]) + 50) / 100;
                        *pixel = mixed as u8;
                    }
                }
                "pasteSupport" => {
                    let image = read_gray(
                        &core_dir()
                            .join("testdata/synthetic/harness/support")
                            .join(w[3]),
                    );
                    for ty in 0..image.height() {
                        for tx in 0..image.width() {
                            let x = n(1) as usize + tx;
                            let y = n(2) as usize + ty;
                            pixels[y * width + x] = image.pixels()[ty * image.width() + tx];
                        }
                    }
                }
                other => panic!("op {other}"),
            }
        }
        let frame = VisionPattern::new(
            CvPattern::new(GrayImage::new(width, height, pixels)?),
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
        self.screenshots.set(self.screenshots.get() + 1);
        if self.fail_screenshots.get() {
            return Err(AutomataError::Platform("screenshot failed".to_string()));
        }
        if let Some(at) = self.recipe.screenshot_fails_at
            && !self.screenshot_failed.get()
            && self.now.get() >= at
        {
            self.screenshot_failed.set(true);
            return Err(AutomataError::Platform("screenshot failed".to_string()));
        }
        let name = self.current_frame();
        let frame = self.compose(&name)?;
        self.record(&format!("screenshot {name}"));
        self.advance(SCREENSHOT_NS);
        Ok(Screenshot::Owned(frame))
    }
}

impl GestureService for Host {
    fn swipe(&self, start: Location, end: Location) -> AutomataResult<()> {
        self.record(&format!(
            "swipe {},{} {},{}",
            start.x, start.y, end.x, end.y
        ));
        self.advance(SWIPE_NS);
        self.swipes.set(self.swipes.get() + 1);
        Ok(())
    }

    fn scroll(&self, _start: Location, _end: Location) -> AutomataResult<()> {
        Err(AutomataError::Unsupported("scroll"))
    }

    fn click(&self, at: Location, times: i32) -> AutomataResult<()> {
        self.record(&format!("click {},{} x{times}", at.x, at.y));
        let cost = self
            .recipe
            .click_costs
            .iter()
            .find(|(location, _)| *location == at)
            .map_or(CLICK_NS, |(_, cost)| *cost);
        self.advance(cost);
        self.clicks.set(self.clicks.get() + 1);
        if self.recipe.tap_fails == Some(self.clicks.get()) {
            return Err(AutomataError::Platform("tap failed".to_string()));
        }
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
        self.advance(nanos);
        Ok(Sleep::Elapsed)
    }
}

impl ScriptControl for Host {
    fn is_exit_requested(&self) -> bool {
        self.exit_requested.get() || self.recipe.exit_at.is_some_and(|at| self.now.get() >= at)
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
        Region::new(0, 0, self.recipe.screen.0, self.recipe.screen.1).unwrap()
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

pub struct Messages<'a> {
    host: &'a Host,
}

fn variant_name(debug: String) -> String {
    debug
        .split(['(', ' ', '{'])
        .next()
        .unwrap_or_default()
        .to_string()
}

impl IScriptMessages for Messages<'_> {
    fn notify(&self, action: ScriptNotify) {
        self.host
            .notified
            .borrow_mut()
            .push((self.host.now.get(), format!("{action:?}")));
        self.host
            .record(&format!("notify {}", variant_name(format!("{action:?}"))));
    }

    fn log(&self, item: ScriptLog) {
        let detail = match &item {
            ScriptLog::FaceCardReadings { readings, support } => readings
                .iter()
                .map(|reading| {
                    format!(
                        " {}/{}/{}",
                        face_text(reading.card),
                        reading
                            .tag_score
                            .map_or("-".to_string(), |score| format!("{score:?}")),
                        reading
                            .face_scores
                            .iter()
                            .map(|(team, score)| format!("{}={score:?}", team_text(*team)))
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                })
                .chain(std::iter::once(format!(
                    " support={}",
                    support.map_or("-", team_text)
                )))
                .collect::<String>(),
            ScriptLog::MaxSkills {
                need_maxed_skills,
                is_skill_maxed,
            } => {
                let flags = |list: &[bool]| -> String {
                    list.iter().map(|v| if *v { 'T' } else { 'F' }).collect()
                };
                format!(" {}/{}", flags(need_maxed_skills), flags(is_skill_maxed))
            }
            ScriptLog::CurrentParty(party) => {
                format!(" {}", party.map_or("-".to_string(), |p| p.to_string()))
            }
            ScriptLog::CaptureMode(enabled) => format!(" {enabled}"),
            ScriptLog::FriendRequest {
                sent,
                fallback_reject,
            } => format!(" {sent} {fallback_reject}"),
            ScriptLog::GrandScoreIgnored { server } => format!(" {server}"),
            _ => String::new(),
        };
        self.host.record(&format!(
            "log {}{detail}",
            variant_name(format!("{item:?}"))
        ));
    }
}

pub type Api<'a> = StandardAutomataApi<'a, VisionPattern>;

pub struct Run<'r, 'a> {
    pub host: &'r Host,
    pub fgo: &'r FgoAutomataApi<'a, Api<'a>>,
    pub transform: &'r dyn Transformer,
    pub transforms: Transforms,
    pub state: &'r mut BattleState<VisionPattern>,
    pub swipe: &'r dyn Swiper,
}

pub fn with_harness<T>(host: &Rc<Host>, body: impl FnOnce(Run<'_, '_>) -> T) -> T {
    let h: &Host = host;
    let game_area = game_area(h.recipe.screen);
    let scale = RealScale::new(&game_area);
    let transform = RealTransformer::new(&game_area, &scale);
    let exit_manager = ExitManager::new(h, h);
    let screenshot_manager = ScreenshotManager::new(&game_area, h, &scale);
    let highlight = RealHighlighter::new(&exit_manager, h, &transform);
    let wait = RealWaiter::new(h, &exit_manager);
    let click = RealClicker::new(h, &exit_manager, &transform);
    let matcher = RealImageMatcher::new(
        &exit_manager,
        &screenshot_manager,
        h,
        &wait,
        &highlight,
        &transform,
        h,
    );
    let api: Api<'_> = StandardAutomataApi::new(
        &screenshot_manager,
        &highlight,
        &click,
        &matcher,
        &transform,
        &h.color,
        &wait,
        h,
    );
    let messages = Messages { host: h };
    let transforms: Transforms =
        Arc::new(ScriptAreaTransforms::new(&scale, &game_area, h.recipe.server, true).unwrap());
    let master = MasterLocations::new(
        transforms.clone(),
        Box::new(ApiBattleMenuFinder::new(&api, &h.images, &messages)),
    )
    .unwrap();
    let locations = Locations::new(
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
    .unwrap();
    let fgo = FgoAutomataApi::new(&api, &h.prefs, &h.images, &locations, &messages);
    let clock: Rc<dyn Clock> = Rc::clone(host) as Rc<dyn Clock>;
    let mut state = BattleState::new(clock);
    let swipe = RealSwiper::new(h, h, &transform);
    body(Run {
        host: h,
        fgo: &fgo,
        transform: &transform,
        transforms: transforms.clone(),
        state: &mut state,
        swipe: &swipe,
    })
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

pub const TRACKER_STEPS: [&str; 15] = [
    "beginTurn",
    "orderChanged",
    "melusine",
    "groupFaces",
    "parse",
    "autoSkill",
    "spam",
    "open",
    "read",
    "back",
    "battleVisible",
    "clickCards",
    "clickCardsNoSpam",
    "selectTarget",
    "animation",
];

fn error_text(error: &ScriptError) -> String {
    match error {
        ScriptError::BattleExit(reason) => variant_name(format!("{reason:?}")),
        other => other.to_string(),
    }
}

fn cards_text(cards: &[ParsedCard]) -> String {
    let text: Vec<String> = cards
        .iter()
        .map(|c| {
            [
                face_text(c.card),
                type_text(c.r#type).to_string(),
                affinity_text(c.affinity).to_string(),
                team_text(c.servant).to_string(),
                c.field_slot.map_or("-", field_text).to_string(),
                c.is_stunned.to_string(),
                c.swapped_from.map_or("-", type_text).to_string(),
            ]
            .join(":")
        })
        .collect();
    if text.is_empty() {
        "-".to_string()
    } else {
        text.join(" ")
    }
}

fn usage_text(usage: &NPUsage) -> String {
    let nps: String = usage.nps.iter().map(|np| np.auto_skill_code()).collect();
    format!(
        "{}:{}:{}",
        if nps.is_empty() { "-".to_string() } else { nps },
        usage.cards_before_np,
        usage
            .direct_cards
            .as_ref()
            .map_or("-".to_string(), ToString::to_string)
    )
}

fn servant_target(code: char) -> ServantTarget {
    match code {
        '1' => ServantTarget::A,
        '2' => ServantTarget::B,
        '3' => ServantTarget::C,
        '7' => ServantTarget::Left,
        '8' => ServantTarget::Right,
        'K' => ServantTarget::Option1,
        'U' => ServantTarget::Option2,
        'M' => ServantTarget::Transform,
        other => panic!("target {other}"),
    }
}

fn face_text(face: Face) -> String {
    ["A", "B", "C", "D", "E"][Face::LIST.iter().position(|f| *f == face).unwrap()].to_string()
}

fn team_text(team: TeamSlot) -> &'static str {
    match team {
        TeamSlot::A => "A",
        TeamSlot::B => "B",
        TeamSlot::C => "C",
        TeamSlot::D => "D",
        TeamSlot::E => "E",
        TeamSlot::F => "F",
        TeamSlot::Unknown => "U",
    }
}

fn field_text(field: FieldSlot) -> &'static str {
    match field {
        FieldSlot::A => "A",
        FieldSlot::B => "B",
        FieldSlot::C => "C",
    }
}

fn field_of(name: &str) -> FieldSlot {
    FieldSlot::LIST["ABC".find(name).unwrap()]
}

fn deployed_text(tracker: &ServantTracker<VisionPattern>) -> String {
    let text: Vec<String> = tracker
        .deployed()
        .iter()
        .map(|(field, team)| format!("{}:{}", field_text(field), team_text(*team)))
        .collect();
    if text.is_empty() {
        "-".to_string()
    } else {
        text.join(" ")
    }
}

fn type_text(t: scripts::enums::card_type_enum::CardTypeEnum) -> &'static str {
    use scripts::enums::card_type_enum::CardTypeEnum::*;
    match t {
        Buster => "Buster",
        Arts => "Arts",
        Quick => "Quick",
        Unknown => "Unknown",
    }
}

fn affinity_text(a: scripts::enums::card_affinity_enum::CardAffinityEnum) -> &'static str {
    use scripts::enums::card_affinity_enum::CardAffinityEnum::*;
    match a {
        Weak => "Weak",
        Normal => "Normal",
        Resist => "Resist",
    }
}

pub struct Modules {
    pub tracker: Option<ServantTracker<VisionPattern>>,
    pub config: BattleConfig,
    pub caster: Caster,
    pub execution: Option<BattleExecution>,
    pub cards: Vec<ParsedCard>,
    pub usage: NPUsage,
}

impl Modules {
    pub fn new(config: BattleConfig) -> Self {
        Modules {
            tracker: None,
            config,
            caster: Caster::new(),
            execution: None,
            cards: Vec::new(),
            usage: NPUsage::none(),
        }
    }
}

fn ensure_execution(modules: &mut Modules) -> Result<(), String> {
    if modules.execution.is_none() {
        modules.execution =
            Some(BattleExecution::new(&modules.config).map_err(|e| error_text(&e))?);
    }
    Ok(())
}

fn card() -> Card {
    Card::new(
        CardParser::new(CardSwapIcon::new()),
        ApplyBraveChains::new(),
    )
}

fn tracker<'m>(
    r: &Run<'_, '_>,
    modules: &'m mut Modules,
) -> Result<&'m mut ServantTracker<VisionPattern>, String> {
    if modules.tracker.is_none() {
        modules.tracker =
            Some(ServantTracker::new(r.fgo, &modules.config).map_err(|e| error_text(&e))?);
    }
    Ok(modules.tracker.as_mut().unwrap())
}

fn run_step(r: &mut Run<'_, '_>, modules: &mut Modules, step: &str) -> Result<String, String> {
    let w: Vec<&str> = step.split(' ').collect();
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let master_locations = &r.fgo.locations.battle.master;
    Ok(match w[0] {
        "choose" => {
            AutoChooseTarget::new()
                .choose(r.fgo, r.state)
                .map_err(|e| err(&e))?;
            r.state
                .chosen_target()
                .map_or("-".to_string(), |t| t.auto_skill_code().to_string())
        }
        "swapPresent" => CardSwapIcon::new()
            .is_present(r.fgo, face(w[1]))
            .map_err(|e| err(&e))?
            .to_string(),
        "swapScore" => format!(
            "{:?}",
            CardSwapIcon::new()
                .score(r.fgo, face(w[1]))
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
        "idle" => {
            r.host.idle(w[1].parse::<u64>().unwrap() * 1_000_000);
            "ok".to_string()
        }
        "beginTurn" => {
            let t = tracker(r, modules)?;
            t.begin_turn(r.fgo).map_err(|e| err(&e))?;
            deployed_text(t)
        }
        "orderChanged" => {
            let starting = match w[1] {
                "A" => Starting::A,
                "B" => Starting::B,
                _ => Starting::C,
            };
            let sub = match w[2] {
                "A" => Sub::A,
                "B" => Sub::B,
                _ => Sub::C,
            };
            let t = tracker(r, modules)?;
            t.order_changed(r.fgo, starting, sub).map_err(|e| err(&e))?;
            deployed_text(t)
        }
        "melusine" => {
            let t = tracker(r, modules)?;
            t.melusine_changed_ascension(r.fgo, field_of(w[1]))
                .map_err(|e| err(&e))?;
            deployed_text(t)
        }
        "groupFaces" => {
            let t = tracker(r, modules)?;
            let groups = t
                .face_cards_grouped_by_servant(r.fgo)
                .map_err(|e| err(&e))?;
            let text: Vec<String> = groups
                .iter()
                .map(|(team, faces)| {
                    format!(
                        "{}:{}",
                        team_text(*team),
                        faces.iter().map(|f| face_text(*f)).collect::<String>()
                    )
                })
                .collect();
            if text.is_empty() {
                "-".to_string()
            } else {
                text.join(" ")
            }
        }
        "parse" => {
            tracker(r, modules)?;
            let t = modules.tracker.as_ref().unwrap();
            let cards = CardParser::new(CardSwapIcon::new())
                .parse(r.fgo, t, &modules.config)
                .map_err(|e| err(&e))?;
            cards
                .iter()
                .map(|c| {
                    [
                        face_text(c.card),
                        type_text(c.r#type).to_string(),
                        affinity_text(c.affinity).to_string(),
                        team_text(c.servant).to_string(),
                        c.field_slot.map_or("-", field_text).to_string(),
                        c.is_stunned.to_string(),
                        c.swapped_from.map_or("-", type_text).to_string(),
                    ]
                    .join(":")
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
        "checkStage" => {
            StageTracker::new()
                .check_current_stage(r.fgo, r.state)
                .map_err(|e| err(&e))?;
            r.state.stage().to_string()
        }
        "checkStageSnap" => {
            let fgo = r.fgo;
            let state = &mut *r.state;
            fgo.api
                .use_same_snap_in(|| StageTracker::new().check_current_stage(fgo, state))
                .map_err(|e| err(&e))?;
            r.state.stage().to_string()
        }
        "nextStage" => {
            r.state.next_stage();
            r.state.stage().to_string()
        }
        "nextTurn" => {
            r.state.next_turn();
            r.state.turn().to_string()
        }
        "position" => {
            let gate = CommandStartGate::new(&modules.config).map_err(|e| format!("{e:?}"))?;
            r.state.command_position =
                Some(gate.position(r.state.stage(), r.state.turn(), r.state.run_total_turns()));
            format!(
                "{},{},{}",
                r.state.command_stage(),
                r.state.command_turn(),
                r.state.command_total_turn()
            )
        }
        "autoSkill" => {
            tracker(r, modules)?;
            ensure_execution(modules)?;
            let fgo = r.fgo;
            let state = &mut *r.state;
            let stage = state.command_stage();
            let turn = state.command_turn();
            let Modules {
                tracker,
                config,
                caster,
                execution,
                usage,
                ..
            } = &mut *modules;
            let tracker = tracker.as_mut().unwrap();
            let execution = execution.as_ref().unwrap();
            let caster = &*caster;
            let config = &*config;
            let hand = CommandHand::new(card());
            let card = card();
            let mut shuffle =
                |tracker: &mut ServantTracker<VisionPattern>,
                 action: &scripts::models::auto_skill_action::ShuffleUntil| {
                    ShuffleUntil::new().execute(
                        fgo,
                        &mut BattleHand {
                            hand: &hand,
                            card: &card,
                            caster,
                            tracker,
                            config,
                        },
                        &mut *state,
                        action,
                    )
                };
            *usage = AutoSkill::new()
                .execute(fgo, execution, caster, tracker, &mut shuffle, stage, turn)
                .map_err(|e| error_text(&e))?;
            usage_text(usage)
        }
        "spam" => {
            tracker(r, modules)?;
            ensure_execution(modules)?;
            SkillSpam::new()
                .spam_skills(
                    r.fgo,
                    modules.tracker.as_mut().unwrap(),
                    r.state,
                    modules.execution.as_ref().unwrap(),
                    &modules.caster,
                )
                .map_err(|e| error_text(&e))?;
            "ok".to_string()
        }
        "open" => {
            tracker(r, modules)?;
            modules.cards = CommandHand::new(card())
                .open(r.fgo, modules.tracker.as_ref().unwrap(), &modules.config)
                .map_err(|e| error_text(&e))?;
            cards_text(&modules.cards)
        }
        "read" => {
            tracker(r, modules)?;
            modules.cards = card()
                .read_command_cards(r.fgo, modules.tracker.as_ref().unwrap(), &modules.config)
                .map_err(|e| error_text(&e))?;
            cards_text(&modules.cards)
        }
        "back" => CommandHand::new(card())
            .back(r.fgo)
            .map_err(|e| error_text(&e))?
            .to_string(),
        "battleVisible" => CommandHand::new(card())
            .battle_visible(r.fgo)
            .map_err(|e| error_text(&e))?
            .to_string(),
        "clickCards" | "clickCardsNoSpam" => {
            tracker(r, modules)?;
            ensure_execution(modules)?;
            let context = CardContext {
                deployed: modules.tracker.as_ref().unwrap().deployed(),
                state: r.state,
                execution: modules.execution.as_ref().unwrap(),
            };
            card()
                .click_command_cards(
                    r.fgo,
                    &context,
                    &modules.caster,
                    &modules.cards,
                    &modules.usage,
                    w[0] == "clickCards",
                )
                .map_err(|e| error_text(&e))?;
            "ok".to_string()
        }
        "selectTarget" => {
            tracker(r, modules)?;
            modules
                .caster
                .select_skill_target(
                    r.fgo,
                    modules.tracker.as_ref().unwrap(),
                    servant_target(w[1].chars().next().unwrap()),
                )
                .map_err(|e| error_text(&e))?;
            "ok".to_string()
        }
        "animation" => {
            tracker(r, modules)?;
            CasterOps::wait_for_animation_to_finish(
                &modules.caster,
                r.fgo,
                DEFAULT_ANIMATION_TIMEOUT,
            )
            .map_err(|e| error_text(&e))?;
            "ok".to_string()
        }
        "shuffled" => r.state.hakuno_shuffled_this_turn.to_string(),
        other => panic!("step {other}"),
    })
}

const BATTLE_LOOP_TURNS: i32 = 20;

pub const BATTLE_STEPS: [&str; 5] = [
    "performBattle",
    "isIdle",
    "resetState",
    "abandonRun",
    "battleLoop",
];

fn battle_text(battle: &Battle<'_, Api<'_>>) -> String {
    let state = battle.state();
    format!(
        "{},{},{}",
        state.stage(),
        state.turn(),
        state.run_total_turns()
    )
}

fn ending_of(error: &ScriptError) -> String {
    if error.is_script_abort() {
        "= abort".to_string()
    } else {
        format!("= error {}", error_text(error))
    }
}

fn battle_step(
    r: &Run<'_, '_>,
    battle: &mut Battle<'_, Api<'_>>,
    step: &str,
) -> Result<String, ScriptError> {
    Ok(match step {
        "performBattle" => {
            battle.perform_battle()?;
            battle_text(battle)
        }
        "isIdle" => battle.is_idle()?.to_string(),
        "resetState" => {
            battle.reset_state()?;
            format!(
                "{} {}",
                battle.state().runs(),
                deployed_text(battle.tracker())
            )
        }
        "abandonRun" => {
            battle.abandon_run();
            format!(
                "{} {}",
                battle_text(battle),
                deployed_text(battle.tracker())
            )
        }
        "battleLoop" => {
            let mut turns = 0;
            while turns < BATTLE_LOOP_TURNS
                && r.fgo
                    .api
                    .use_same_snap_in(|| -> ScriptResult<bool> { battle.is_idle() })?
            {
                battle.perform_battle()?;
                r.fgo.api.wait(Duration::from_millis(500), true)?;
                turns += 1;
            }
            format!("{turns} {}", battle_text(battle))
        }
        other => panic!("battle step {other}"),
    })
}

fn run_battle(r: &Run<'_, '_>, config: &BattleConfig, steps: &[String], clock: Rc<dyn Clock>) {
    let supported = match SupportedConfig::check(config, r.fgo.prefs.game_server()) {
        Ok(supported) => supported,
        Err(reason) => {
            r.host
                .push(format!("= error {}", variant_name(format!("{reason:?}"))));
            return;
        }
    };
    let mut battle = match Battle::new(r.fgo, supported, clock) {
        Ok(battle) => battle,
        Err(error) => {
            r.host.push(ending_of(&error));
            return;
        }
    };
    for step in steps {
        let result = if let Some(ms) = step.strip_prefix("idle ") {
            r.host.idle(ms.parse::<u64>().unwrap() * 1_000_000);
            Ok("ok".to_string())
        } else {
            battle_step(r, &mut battle, step)
        };
        match result {
            Ok(value) => r.host.push(format!("= {step} {value}")),
            Err(error) => {
                r.host.push(ending_of(&error));
                return;
            }
        }
    }
    r.host.push("= end".to_string());
}

pub fn run(recipe_text: &str) -> Vec<String> {
    let host = Host::new(recipe_text);
    with_harness(&host, |mut r| {
        let steps = r.host.recipe.steps.clone();
        if steps == ["autoBattle"] {
            let _ = run_auto_battle(&r, Rc::clone(&host) as Rc<dyn Clock>);
            return;
        }
        if steps
            .iter()
            .any(|step| LAUNCH_STEPS.contains(&step.split(' ').next().unwrap_or_default()))
        {
            run_launch(&mut r, &steps, Rc::clone(&host) as Rc<dyn Clock>);
            return;
        }
        if steps
            .iter()
            .any(|step| REFILL_STEPS.contains(&step.split(' ').next().unwrap_or_default()))
        {
            run_refill(&r, &steps);
            return;
        }
        if steps
            .iter()
            .any(|step| SUPPORT_STEPS.contains(&step.split(' ').next().unwrap_or_default()))
        {
            run_support(&r, &steps, Rc::clone(&host) as Rc<dyn Clock>);
            return;
        }
        if steps
            .iter()
            .any(|step| BATTLE_STEPS.contains(&step.split(' ').next().unwrap_or_default()))
        {
            let config = r.host.recipe.battle_config();
            run_battle(&r, &config, &steps, Rc::clone(&host) as Rc<dyn Clock>);
            return;
        }
        let mut modules = Modules::new(r.host.recipe.battle_config());
        let mut ending = "= end".to_string();
        if steps
            .iter()
            .any(|step| TRACKER_STEPS.contains(&step.split(' ').next().unwrap_or_default()))
            && let Err(error) = tracker(&r, &mut modules)
        {
            ending = format!("= error {error}");
        }
        for step in steps {
            if ending != "= end" {
                break;
            }
            match run_step(&mut r, &mut modules, &step) {
                Ok(value) => r.host.push(format!("= {step} {value}")),
                Err(error) => {
                    ending = format!("= error {error}");
                    break;
                }
            }
        }
        r.host.push(ending);
    });
    host.trace()
}

pub const REFILL_STEPS: [&str; 3] = ["refill", "refills", "autoDecrement"];

pub const LAUNCH_STEPS: [&str; 10] = [
    "party",
    "launch",
    "needsWithdraw",
    "withdraw",
    "ceDrops",
    "ceCount",
    "ceAfter",
    "runs",
    "capture",
    "missionPopup",
];

fn location_text(l: Location) -> String {
    format!("{},{}", l.x, l.y)
}

fn run_launch(r: &mut Run<'_, '_>, steps: &[String], clock: Rc<dyn Clock>) {
    let config = r.host.recipe.battle_config();
    let run = match SupportedRun::check(&config, &r.host.prefs) {
        Ok(run) => run,
        Err(reason) => {
            r.host
                .push(format!("= error {}", variant_name(format!("{reason:?}"))));
            return;
        }
    };
    let tuning = r.host.prefs.quest_tuning();
    let _ = run;
    let mut launch = QuestLaunch::new(config.party, tuning);
    let mut retreat = TurnLimitRetreat::new(&config, r.host.prefs.game_server());
    let mut drops = CEDropsTracker::new();
    let mut capture = CaptureBattleTracker::new();
    let popup = MissionPopupClear::new(r.fgo.locations.mission_popup_clear_click);
    let ending = launch_steps(
        r,
        steps,
        &clock,
        &mut launch,
        &mut retreat,
        &mut drops,
        &mut capture,
        popup,
    );
    r.host.push(ending);
    if steps.iter().any(|step| {
        ["ceDrops", "ceCount", "ceAfter", "runs"]
            .contains(&step.split(' ').next().unwrap_or_default())
    }) {
        let ces = if steps.iter().any(|step| step == "ceAfter") {
            String::new()
        } else {
            let after = drops.limit_after(&r.host.prefs);
            format!(" ces={} {}", after.should_limit_ces, after.limit_ces)
        };
        r.host.push(format!("= state runs={}{ces}", r.state.runs()));
    }
}

#[allow(clippy::too_many_arguments)]
fn launch_steps(
    r: &mut Run<'_, '_>,
    steps: &[String],
    clock: &Rc<dyn Clock>,
    launch: &mut QuestLaunch,
    retreat: &mut TurnLimitRetreat,
    drops: &mut CEDropsTracker,
    capture: &mut CaptureBattleTracker,
    popup: MissionPopupClear,
) -> String {
    let withdraw = Withdraw::new();
    for step in steps {
        let fgo = r.fgo;
        let result: ScriptResult<String> = match step.as_str() {
            "party" => launch.select_party(fgo).map(|()| "ok".to_string()),
            "launch" => launch.start(fgo).map(|()| "ok".to_string()),
            "needsWithdraw" => withdraw.needs_to_withdraw(fgo).map(|v| v.to_string()),
            "withdraw" => withdraw.withdraw(fgo, retreat).map(|done| {
                format!(
                    "{done} wipes={} streak={}",
                    retreat.wipe_count(),
                    retreat.streak()
                )
            }),
            "ceDrops" => drops
                .look_for_ce_drops(fgo, r.state)
                .map(|()| "ok".to_string()),
            "ceCount" => Ok(drops.count().to_string()),
            "ceAfter" => {
                let after = drops.limit_after(&r.host.prefs);
                Ok(format!("{} {}", after.should_limit_ces, after.limit_ces))
            }
            "runs" => Ok(r.state.runs().to_string()),
            "capture" => {
                capture.start(fgo);
                Ok("ok".to_string())
            }
            "missionPopup" => popup
                .clear(
                    fgo.api,
                    &**clock,
                    r.host.prefs.mission_popup_clear_duration(),
                )
                .map(|()| "ok".to_string()),
            other => {
                if let Some(ms) = other.strip_prefix("idle ") {
                    r.host.idle(ms.parse::<u64>().unwrap() * 1_000_000);
                    Ok("ok".to_string())
                } else {
                    panic!("launch step {other}")
                }
            }
        };
        match result {
            Ok(value) => r.host.push(format!("= {step} {value}")),
            Err(error) => return ending_of(&error),
        }
    }
    "= end".to_string()
}

fn run_refill(r: &Run<'_, '_>, steps: &[String]) {
    let config = r.host.recipe.battle_config();
    let supported = match SupportedRun::check(&config, &r.host.prefs) {
        Ok(supported) => supported,
        Err(reason) => {
            r.host
                .push(format!("= error {}", variant_name(format!("{reason:?}"))));
            return;
        }
    };
    let mut refill = Refill::new(supported.into_parts().refill);
    for step in steps {
        let result: ScriptResult<String> = match step.as_str() {
            "refill" => refill.refill(r.fgo).map(|()| "ok".to_string()),
            "refills" => Ok(refill.times_refilled().to_string()),
            "autoDecrement" => Ok(refill
                .copper_count_after()
                .unwrap_or_else(|| {
                    r.host
                        .prefs
                        .selected_server_config_pref()
                        .current_apple_count()
                })
                .to_string()),
            other => {
                if let Some(ms) = other.strip_prefix("idle ") {
                    r.host.idle(ms.parse::<u64>().unwrap() * 1_000_000);
                    Ok("ok".to_string())
                } else {
                    panic!("refill step {other}")
                }
            }
        };
        match result {
            Ok(value) => r.host.push(format!("= {step} {value}")),
            Err(error) => {
                r.host.push(ending_of(&error));
                return;
            }
        }
    }
    r.host.push("= end".to_string());
}

pub const SUPPORT_STEPS: [&str; 27] = [
    "selectSupport",
    "preferred",
    "servantCheck",
    "ceCheck",
    "friendNameCheck",
    "isInSupport",
    "refreshAvailable",
    "dialog",
    "noSupports",
    "someSupports",
    "listLoaded",
    "scrollDown",
    "scrollToTop",
    "class",
    "needsRetry",
    "retry",
    "waitLoad",
    "waitLoadCatching",
    "refresh",
    "select",
    "first",
    "bounds",
    "friend",
    "friendRow",
    "star",
    "grand",
    "skills",
];

pub fn region_text(r: Region) -> String {
    format!("{},{},{},{}", r.x(), r.y(), r.width(), r.height())
}

fn parse_region(text: &str) -> Region {
    let n: Vec<i32> = text.split(',').map(|v| v.parse().unwrap()).collect();
    Region::new(n[0], n[1], n[2], n[3]).unwrap()
}

#[allow(clippy::too_many_arguments)]
fn support_step<'a>(
    r: &Run<'_, 'a>,
    support: &mut Support<'_, Api<'a>>,
    supported: SupportedConfig<'_>,
    screen: &dyn SupportScreen,
    refresher: &SupportScreenRefresher<'_, Api<'a>>,
    picker: SupportClassPicker<'_>,
    bounds: &mut Vec<SupportBounds>,
    step: &str,
) -> ScriptResult<String> {
    let w: Vec<&str> = step.split(' ').collect();
    Ok(match w[0] {
        "isInSupport" => is_in_support(r.fgo)?.to_string(),
        "refreshAvailable" => screen.refresh_available()?.to_string(),
        "dialog" => screen.is_any_dialog_open()?.to_string(),
        "noSupports" => screen.no_supports_present()?.to_string(),
        "someSupports" => screen.some_supports_present()?.to_string(),
        "listLoaded" => screen.is_list_loaded()?.to_string(),
        "scrollDown" => {
            screen.scroll_down()?;
            "ok".to_string()
        }
        "scrollToTop" => {
            screen.scroll_to_top()?;
            "ok".to_string()
        }
        "class" => {
            screen.click(SupportClass::from_name(w[1]).unwrap())?;
            "ok".to_string()
        }
        "needsRetry" => ConnectionRetry::new().needs_to_retry(r.fgo)?.to_string(),
        "retry" => {
            ConnectionRetry::new().retry(r.fgo)?;
            "ok".to_string()
        }
        "waitLoad" => {
            refresher.wait_for_support_screen_to_load()?;
            "ok".to_string()
        }
        "waitLoadCatching" => match refresher.wait_for_support_screen_to_load() {
            Ok(()) => "ok".to_string(),
            Err(error) if !error.is_script_abort() => "failed".to_string(),
            Err(error) => return Err(error),
        },
        "refresh" => {
            refresher.refresh_support_list()?;
            "ok".to_string()
        }
        "select" => {
            let support_loop =
                SupportSelectionLoop::new(screen, r.fgo.prefs.support(), refresher, picker);
            let found = if w[1] == "First" {
                support_loop.select(&mut FirstSupportSelection::new(r.fgo))?
            } else {
                support_loop.select(&mut ManualSupportSelection)?
            };
            found.to_string()
        }
        "first" => format!("{:?}", FirstSupportSelection::new(r.fgo).select()?),
        "bounds" => {
            *bounds = SupportBoundsFinder::new().all(r.fgo)?;
            if bounds.is_empty() {
                "-".to_string()
            } else {
                bounds
                    .iter()
                    .map(|b| region_text(b.region))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
        "friend" => SupportFriendChecker::new()
            .is_friend(r.fgo, None)?
            .to_string(),
        "friendRow" => SupportFriendChecker::new()
            .is_friend(r.fgo, Some(bounds[w[1].parse::<usize>().unwrap()]))?
            .to_string(),
        "star" => SupportSelectionStarChecker::new()
            .is_star_present(r.fgo, parse_region(w[1]))?
            .to_string(),
        "grand" => SupportSelectionGrandChecker::new()
            .is_grand_present(r.fgo, parse_region(w[1]))?
            .to_string(),
        "skills" => SupportSkillLevelReader::new()
            .read(
                r.fgo,
                bounds[w[1].parse::<usize>().unwrap()],
                w[2] == "append",
            )?
            .iter()
            .map(bool::to_string)
            .collect::<Vec<_>>()
            .join(","),
        "idle" => {
            r.host.idle(w[1].parse::<u64>().unwrap() * 1_000_000);
            "ok".to_string()
        }
        "selectSupport" => {
            support.select_support()?;
            "ok".to_string()
        }
        "preferred" => format!(
            "{:?}",
            PreferredSupportSelection::new(r.fgo, supported).select()?
        ),
        "servantCheck" => ServantSelection::new()
            .check(
                r.fgo,
                &supported.config().support,
                &supported.config().support.preferred_servants,
                bounds[w[1].parse::<usize>().unwrap()],
            )?
            .to_string(),
        "ceCheck" => CESelection::new()
            .check(
                r.fgo,
                &supported.config().support,
                &supported.config().support.preferred_ces,
                bounds[w[1].parse::<usize>().unwrap()],
            )?
            .to_string(),
        "friendNameCheck" => FriendSelection::new()
            .check(
                r.fgo,
                &supported.config().support.friend_names,
                bounds[w[1].parse::<usize>().unwrap()],
            )?
            .to_string(),
        other => panic!("support step {other}"),
    })
}

fn run_support(r: &Run<'_, '_>, steps: &[String], clock: Rc<dyn Clock>) {
    let config = r.host.recipe.battle_config();
    let supported = match SupportedConfig::check(&config, r.fgo.prefs.game_server()) {
        Ok(supported) => supported,
        Err(reason) => {
            r.host
                .push(format!("= error {}", variant_name(format!("{reason:?}"))));
            return;
        }
    };
    let screen = RealSupportScreen::new(r.fgo, r.swipe);
    let picker = SupportClassPicker::new(&screen, supported);
    let refresher =
        SupportScreenRefresher::new(r.fgo, &screen, ConnectionRetry::new(), picker, clock);
    let mut bounds = Vec::new();
    let mut support = Support::new(r.fgo, supported, &screen, &refresher);
    for step in steps {
        match support_step(
            r,
            &mut support,
            supported,
            &screen,
            &refresher,
            picker,
            &mut bounds,
            step,
        ) {
            Ok(value) => r.host.push(format!("= {step} {value}")),
            Err(error) => {
                r.host.push(ending_of(&error));
                return;
            }
        }
    }
    r.host.push("= end".to_string());
}

fn run_auto_battle(r: &Run<'_, '_>, clock: Rc<dyn Clock>) -> Option<(AutoBattleExit, i32)> {
    let config = r.host.recipe.battle_config();
    let run = match SupportedRun::check(&config, &r.host.prefs) {
        Ok(run) => run,
        Err(reason) => {
            r.host
                .push(format!("= error {}", variant_name(format!("{reason:?}"))));
            return None;
        }
    };
    let screen = RealSupportScreen::new(r.fgo, r.swipe);
    let picker = SupportClassPicker::new(&screen, run.supported());
    let refresher = SupportScreenRefresher::new(
        r.fgo,
        &screen,
        ConnectionRetry::new(),
        picker,
        Rc::clone(&clock),
    );
    let mut auto = match AutoBattle::new(r.fgo, run, &screen, &refresher, clock) {
        Ok(auto) => auto,
        Err(error) => {
            r.host.push(ending_of(&error));
            return None;
        }
    };
    let Err(exit) = auto.script();
    let s = &exit.state;
    r.host.push(format!(
        "= autoBattle {}",
        variant_name(format!("{:?}", exit.reason))
    ));
    r.host.push(format!(
        "= state runs={} runLimit={} refills={} refillLimit={} ces={} wipes={} retreats={} streak={}",
        s.times_ran,
        s.run_limit.map_or("-".to_string(), |l| l.to_string()),
        s.times_refilled,
        s.refill_limit.map_or("-".to_string(), |l| l.to_string()),
        s.ce_drop_count,
        s.wipe_withdraw_count,
        s.turn_limit_retreat_count,
        auto.battle().turn_limit_retreat().streak()
    ));
    let copper = s
        .copper_apples_after
        .unwrap_or(r.host.prefs.selected_server_config_pref().copper_apple);
    r.host.push(format!(
        "= persist limitRuns={} {} copper={copper} limitCEs={} {} completed={}",
        s.run_limit_after.should_limit_runs,
        s.run_limit_after.limit_runs,
        s.ce_limit_after.should_limit_ces,
        s.ce_limit_after.limit_ces,
        r.host.prefs.completed_runs().unwrap_or(0)
    ));
    r.host.push("= end".to_string());
    let stage = auto.battle().state().stage();
    Some((exit, stage))
}

pub struct AutoBattleRun {
    pub trace: Vec<String>,
    pub exit: Option<AutoBattleExit>,
    pub stage: Option<i32>,
    pub completed_runs: Option<i32>,
    pub notified: Vec<(u64, String)>,
    pub opened: Vec<String>,
}

pub fn run_auto_battle_recipe(recipe_text: &str) -> AutoBattleRun {
    let host = Host::new(recipe_text);
    let ended = with_harness(&host, |r| {
        assert_eq!(r.host.recipe.steps, ["autoBattle"]);
        run_auto_battle(&r, Rc::clone(&host) as Rc<dyn Clock>)
    });
    AutoBattleRun {
        trace: host.trace(),
        exit: ended.as_ref().map(|(exit, _)| exit.clone()),
        stage: ended.map(|(_, stage)| stage),
        completed_runs: host.prefs.completed_runs(),
        notified: host.notified.borrow().clone(),
        opened: host.opened.borrow().clone(),
    }
}

pub fn bounds_candidates(recipe_text: &str) -> Candidates {
    let host = Host::new(recipe_text);
    with_harness(&host, |r| {
        let search = r.fgo.locations.support.confirm_setup_button_region;
        let image_region = r.transform.to_image(search).unwrap();
        let template = r
            .host
            .images
            .get(Images::SupportConfirmSetupButton, None)
            .unwrap();
        r.host
            .recipe
            .frame_names()
            .into_iter()
            .map(|name| {
                let frame = r.host.compose(&name).unwrap();
                let cropped = frame.crop(image_region).unwrap();
                let list = cropped
                    .find_matches(&template, CANDIDATE_SIMILARITY)
                    .unwrap()
                    .take(BOUNDS_CANDIDATES)
                    .map(|found| {
                        let found = found.unwrap();
                        Candidate {
                            x: found.region.x(),
                            y: found.region.y(),
                            score: found.score,
                        }
                    })
                    .collect();
                (name, list)
            })
            .collect()
    })
}

pub fn frame_hashes(recipe_text: &str) -> Vec<String> {
    let host = Host::new(recipe_text);
    host.recipe
        .frame_names()
        .iter()
        .map(|name| {
            let frame = host.compose(name).unwrap();
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for byte in frame.pattern().image().pixels() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
            format!("{name} {hash:016x}")
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub x: i32,
    pub y: i32,
    pub score: f64,
}

pub type Candidates = Vec<(String, Vec<Candidate>)>;

pub fn parse_candidates(text: &str) -> Candidates {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut words = line.split(' ');
            let frame = words.next().unwrap().to_string();
            let list = words
                .map(|item| {
                    let (at, score) = item.split_once('@').unwrap();
                    let (x, y) = at.split_once(',').unwrap();
                    Candidate {
                        x: x.parse().unwrap(),
                        y: y.parse().unwrap(),
                        score: score.parse().unwrap(),
                    }
                })
                .collect();
            (frame, list)
        })
        .collect()
}

pub fn battle_menu_candidates(recipe_text: &str) -> Candidates {
    candidates_in(
        recipe_text,
        |r| {
            r.fgo
                .locations
                .battle
                .master
                .battle_menu_search_region()
                .unwrap()
        },
        Images::BattleMenu,
    )
}

pub fn close_candidates(recipe_text: &str) -> Candidates {
    candidates_in(
        recipe_text,
        |r| r.fgo.locations.battle.shuffle_np_shortage_region,
        Images::Close,
    )
}

fn candidates_in(
    recipe_text: &str,
    region: impl Fn(&Run<'_, '_>) -> Region,
    image: Images,
) -> Candidates {
    let host = Host::new(recipe_text);
    with_harness(&host, |r| {
        let search = region(&r);
        let image_region = r.transform.to_image(search).unwrap();
        let template = r.host.images.get(image, None).unwrap();
        r.host
            .recipe
            .frame_names()
            .into_iter()
            .map(|name| {
                let frame = r.host.compose(&name).unwrap();
                let cropped = frame.crop(image_region).unwrap();
                let list = cropped
                    .find_matches(&template, CANDIDATE_SIMILARITY)
                    .unwrap()
                    .take(CANDIDATES)
                    .map(|found| {
                        let found = found.unwrap();
                        Candidate {
                            x: found.region.x(),
                            y: found.region.y(),
                            score: found.score,
                        }
                    })
                    .collect();
                (name, list)
            })
            .collect()
    })
}

pub fn read_file(name: &str, extension: &str) -> Option<String> {
    fs::read_to_string(core_dir().join(format!("testdata/traces/harness/{name}.{extension}")))
        .ok()
        .map(|text| text.replace("\r\n", "\n"))
}

pub fn scenario(name: &str) -> (String, Vec<String>) {
    let recipe = read_file(name, "recipe").unwrap();
    let expected = read_file(name, "txt")
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    (recipe, expected)
}

pub fn expected_hashes(name: &str) -> Vec<String> {
    read_file(name, "frames")
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

#[derive(Debug, Default, PartialEq)]
pub struct Comparison {
    pub failures: Vec<String>,
    pub ties: Vec<String>,
}

fn chosen_in_band(kotlin: &[Candidate], rust: &[Candidate]) -> Option<(Candidate, Candidate)> {
    let (Some(k), Some(r)) = (kotlin.first(), rust.first()) else {
        return None;
    };
    if (k.x, k.y) == (r.x, r.y) {
        return None;
    }
    let in_band = |list: &[Candidate], top: &Candidate, x: i32, y: i32| {
        list.iter()
            .any(|c| (c.x, c.y) == (x, y) && (c.score - top.score).abs() <= TIE_BAND)
    };
    if in_band(kotlin, k, r.x, r.y) || in_band(rust, r, k.x, k.y) {
        Some((k.clone(), r.clone()))
    } else {
        None
    }
}

fn describe(list: &[Candidate]) -> String {
    list.iter()
        .take(2)
        .map(|c| format!("{},{}@{:?}", c.x, c.y, c.score))
        .collect::<Vec<_>>()
        .join(" ")
}

fn result_line(line: &str) -> Option<(&str, &str)> {
    line.strip_prefix("= ")?.rsplit_once(' ')
}

const READINGS: &str = " log FaceCardReadings";

type Reading = (String, Option<f64>, Vec<(String, f64)>);

fn readings(line: &str) -> Option<(&str, Vec<Reading>)> {
    readings_with_support(line).map(|(at, parsed, _)| (at, parsed))
}

fn readings_with_support(line: &str) -> Option<(&str, Vec<Reading>, String)> {
    let (at, rest) = line.split_once(READINGS)?;
    let (rest, support) = rest.rsplit_once(" support=").unwrap_or((rest, ""));
    let mut parsed = Vec::new();
    for item in rest.split(' ').filter(|item| !item.is_empty()) {
        let mut parts = item.splitn(3, '/');
        let card = parts.next()?.to_string();
        let tag = match parts.next()? {
            "-" => None,
            score => Some(score.parse::<f64>().ok()?),
        };
        let mut scores = Vec::new();
        for entry in parts.next()?.split(',').filter(|entry| !entry.is_empty()) {
            let (team, score) = entry.split_once('=')?;
            scores.push((team.to_string(), score.parse::<f64>().ok()?));
        }
        parsed.push((card, tag, scores));
    }
    Some((at, parsed, support.to_string()))
}

fn readings_close(expected: &str, actual: &str) -> bool {
    let (Some((at_e, e, support_e)), Some((at_a, a, support_a))) = (
        readings_with_support(expected),
        readings_with_support(actual),
    ) else {
        return false;
    };
    let close = |x: f64, y: f64| (x - y).abs() <= SCORE_TOLERANCE;
    at_e == at_a
        && support_e == support_a
        && e.len() == a.len()
        && e.iter().zip(&a).all(|((ce, te, se), (ca, ta, sa))| {
            ce == ca
                && match (te, ta) {
                    (None, None) => true,
                    (Some(x), Some(y)) => close(*x, *y),
                    _ => false,
                }
                && se.len() == sa.len()
                && se
                    .iter()
                    .zip(sa)
                    .all(|((te, xe), (ta, xa))| te == ta && close(*xe, *xa))
        })
}

fn step_readings(lines: &[String], index: usize) -> Option<Vec<Reading>> {
    step_support(lines, index).map(|(parsed, _)| parsed)
}

fn step_support(lines: &[String], index: usize) -> Option<(Vec<Reading>, String)> {
    lines[..index]
        .iter()
        .rev()
        .take_while(|line| !line.starts_with("= "))
        .find_map(|line| readings_with_support(line).map(|(_, parsed, support)| (parsed, support)))
}

fn in_grouping_order(groups: &[(String, Vec<char>)], support: &str) -> bool {
    let mut rest: Vec<&(String, Vec<char>)> = groups.iter().collect();
    if support != "-" {
        if rest.first().is_none_or(|(team, _)| team != support) {
            return false;
        }
        rest.remove(0);
    }
    let firsts: Vec<Option<char>> = rest
        .iter()
        .map(|(_, faces)| faces.iter().min().copied())
        .collect();
    firsts.iter().all(Option::is_some) && firsts.windows(2).all(|pair| pair[0] < pair[1])
}

fn owners(value: &str) -> Option<HashMap<char, String>> {
    let mut owners = HashMap::new();
    if value == "-" {
        return Some(owners);
    }
    for group in value.split(' ') {
        let (team, faces) = group.split_once(':')?;
        for face in faces.chars() {
            if owners.insert(face, team.to_string()).is_some() {
                return None;
            }
        }
    }
    Some(owners)
}

fn face_scores(readings: &[Reading], card: char) -> Option<&[(String, f64)]> {
    readings
        .iter()
        .find(|(c, _, _)| c.chars().eq([card]))
        .map(|(_, _, scores)| scores.as_slice())
}

fn face_tie(
    expected: &[String],
    actual: &[String],
    index: usize,
    value_e: &str,
    value_a: &str,
) -> bool {
    let (Some((kotlin, support_k)), Some((rust, support_r)), Some(owners_k), Some(owners_r)) = (
        step_support(expected, index),
        step_support(actual, index),
        owners(value_e),
        owners(value_a),
    ) else {
        return false;
    };
    if support_k.is_empty() {
        return false;
    }
    let empty = |value: &str| -> Vec<String> {
        value
            .split(' ')
            .filter(|group| group.ends_with(':'))
            .map(str::to_string)
            .collect()
    };
    if empty(value_e) != empty(value_a) {
        return false;
    }
    let mut cards: Vec<char> = owners_k.keys().chain(owners_r.keys()).copied().collect();
    cards.sort_unstable();
    cards.dedup();
    let mut differing: Vec<char> = Vec::new();
    for card in cards {
        let (Some(owner_k), Some(owner_r)) = (owners_k.get(&card), owners_r.get(&card)) else {
            return false;
        };
        if owner_k == owner_r {
            continue;
        }
        differing.push(card);
        for (side, own) in [(&kotlin, owner_k), (&rust, owner_r)] {
            let Some(scores) = face_scores(side, card) else {
                return false;
            };
            let score_of = |team: &String| {
                scores
                    .iter()
                    .find(|(t, _)| t == team)
                    .map(|(_, score)| *score)
            };
            let (Some(s_own), Some(s_k), Some(s_r)) =
                (score_of(own), score_of(owner_k), score_of(owner_r))
            else {
                return false;
            };
            if scores.iter().any(|(_, score)| *score > s_own) {
                return false;
            }
            if (s_k - s_r).abs() > TIE_BAND {
                return false;
            }
        }
    }
    let groups_k = groups(value_e);
    let groups_r = groups(value_a);
    !differing.is_empty()
        && kept(&groups_k, &differing) == kept(&groups_r, &differing)
        && same_order_inside_groups(&groups_k, &groups_r)
        && in_grouping_order(&groups_k, &support_k)
        && in_grouping_order(&groups_r, &support_r)
}

fn groups(value: &str) -> Vec<(String, Vec<char>)> {
    if value == "-" {
        return Vec::new();
    }
    value
        .split(' ')
        .filter_map(|group| group.split_once(':'))
        .map(|(team, faces)| (team.to_string(), faces.chars().collect()))
        .collect()
}

fn kept(groups: &[(String, Vec<char>)], differing: &[char]) -> Vec<String> {
    groups
        .iter()
        .map(|(team, faces)| {
            let rest: String = faces.iter().filter(|f| !differing.contains(f)).collect();
            if !faces.is_empty() && rest.is_empty() {
                "*".to_string()
            } else {
                format!("{team}:{rest}")
            }
        })
        .collect()
}

fn same_order_inside_groups(kotlin: &[(String, Vec<char>)], rust: &[(String, Vec<char>)]) -> bool {
    let place = |groups: &[(String, Vec<char>)], card: char| {
        groups
            .iter()
            .enumerate()
            .find_map(|(g, (_, faces))| faces.iter().position(|f| *f == card).map(|i| (g, i)))
    };
    let cards: Vec<char> = kotlin.iter().flat_map(|(_, faces)| faces.clone()).collect();
    cards.iter().all(|x| {
        cards.iter().all(|y| {
            match (
                place(kotlin, *x),
                place(kotlin, *y),
                place(rust, *x),
                place(rust, *y),
            ) {
                (Some((gkx, ikx)), Some((gky, iky)), Some((grx, irx)), Some((gry, iry)))
                    if gkx == gky && grx == gry =>
                {
                    (ikx < iky) == (irx < iry)
                }
                _ => true,
            }
        })
    })
}

fn click_line(line: &str) -> Option<(&str, &str, &str)> {
    let (time, rest) = line.split_once(" click ")?;
    let (at, times) = rest.split_once(' ')?;
    Some((time, at, times))
}

pub struct Search<'s> {
    pub kotlin: &'s Candidates,
    pub rust: &'s Candidates,
    pub derive: &'s dyn Fn(&str, &Candidate) -> Option<String>,
    pub clicks: &'s [&'s str],
    pub once: bool,
}

pub const MENU_CLICKS: [&str; 4] = [
    "click masterSkillOpenClick",
    "click locateMaster A",
    "click locateMaster B",
    "click locateMaster C",
];

pub const CLOSE_CLICKS: [&str; 1] = ["click close"];

struct Excused {
    kotlin: String,
    rust: String,
    k: Candidate,
    r: Candidate,
}

fn excused(search: &Search<'_>, frame: Option<&String>, e: &str, a: &str) -> Option<Excused> {
    let lookup = |list: &Candidates| {
        frame
            .and_then(|f| list.iter().find(|(n, _)| n == f))
            .map(|(_, c)| c.clone())
            .unwrap_or_default()
    };
    let kotlin = lookup(search.kotlin);
    let rust = lookup(search.rust);
    let (k, r) = chosen_in_band(&kotlin, &rust)?;
    let derive = search.derive;
    let tie = match (result_line(e), result_line(a), click_line(e), click_line(a)) {
        (Some((step_e, value_e)), Some((step_a, value_a)), _, _) => {
            step_e == step_a
                && derive(step_e, &k).as_deref() == Some(value_e)
                && derive(step_a, &r).as_deref() == Some(value_a)
        }
        (_, _, Some((time_e, at_e, times_e)), Some((time_a, at_a, times_a))) => {
            time_e == time_a
                && times_e == times_a
                && search.clicks.iter().any(|step| {
                    derive(step, &k).as_deref() == Some(at_e)
                        && derive(step, &r).as_deref() == Some(at_a)
                })
        }
        _ => false,
    };
    tie.then(|| Excused {
        kotlin: describe(&kotlin),
        rust: describe(&rust),
        k,
        r,
    })
}

fn from_other_side(search: &Search<'_>, line: &str, own: &Candidate, other: &Candidate) -> bool {
    let derive = search.derive;
    if let Some((step, value)) = result_line(line) {
        return derive(step, other).as_deref() == Some(value)
            && derive(step, own).as_deref() != Some(value);
    }
    if let Some((_, at, _)) = click_line(line) {
        let derived = |c: &Candidate| {
            search
                .clicks
                .iter()
                .any(|step| derive(step, c).as_deref() == Some(at))
        };
        return derived(other) && !derived(own);
    }
    false
}

pub fn compare_searches(
    expected: &[String],
    actual: &[String],
    searches: &[Search<'_>],
) -> Comparison {
    let mut result = Comparison::default();
    if expected.len() != actual.len() {
        result
            .failures
            .push(format!("length {} != {}", expected.len(), actual.len()));
    }
    let mut frame: Option<String> = None;
    let mut segment = 0;
    let mut segments: Vec<usize> = Vec::new();
    let mut tied: Vec<(usize, usize, Candidate, Candidate)> = Vec::new();
    for (index, (e, a)) in expected.iter().zip(actual).enumerate() {
        if let Some(name) = e.split_once(" screenshot ").map(|(_, name)| name) {
            frame = Some(name.to_string());
            segment += 1;
        }
        segments.push(segment);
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
        if readings_close(e, a) {
            continue;
        }
        if let (Some(value_e), Some(value_a)) = (
            e.strip_prefix("= groupFaces "),
            a.strip_prefix("= groupFaces "),
        ) && face_tie(expected, actual, index, value_e, value_a)
        {
            result.ties.push(format!(
                "face tie line {}: kotlin {e:?} [{}] rust {a:?} [{}]",
                index + 1,
                step_readings(expected, index)
                    .and_then(|r| r.first().map(|(_, _, s)| format!("{s:?}")))
                    .unwrap_or_default(),
                step_readings(actual, index)
                    .and_then(|r| r.first().map(|(_, _, s)| format!("{s:?}")))
                    .unwrap_or_default()
            ));
            continue;
        }
        if let Some((position, found)) =
            searches.iter().enumerate().find_map(|(position, search)| {
                excused(search, frame.as_ref(), e, a).map(|found| (position, found))
            })
        {
            result.ties.push(format!(
                "tie line {}: kotlin {e:?} [{}] rust {a:?} [{}]",
                index + 1,
                found.kotlin,
                found.rust
            ));
            let scope = if searches[position].once {
                0
            } else {
                segments[index]
            };
            tied.push((scope, position, found.k, found.r));
            continue;
        }
        result
            .failures
            .push(format!("line {}: kotlin {e:?} rust {a:?}", index + 1));
    }
    for (scope, position, k, r) in &tied {
        let search = &searches[*position];
        if tied
            .iter()
            .any(|(g, p, k2, r2)| g == scope && p == position && (k2 != k || r2 != r))
        {
            result.failures.push(format!(
                "search {position} scope {scope}: ties chosen from different candidates"
            ));
        }
        for (index, (e, a)) in expected.iter().zip(actual).enumerate() {
            if !search.once && segments[index] != *scope {
                continue;
            }
            if from_other_side(search, e, k, r) {
                result.failures.push(format!(
                    "line {}: kotlin {e:?} is derived from the rust candidate",
                    index + 1
                ));
            }
            if from_other_side(search, a, r, k) {
                result.failures.push(format!(
                    "line {}: rust {a:?} is derived from the kotlin candidate",
                    index + 1
                ));
            }
        }
    }
    result.failures.dedup();
    result
}

pub fn compare(
    expected: &[String],
    actual: &[String],
    kotlin_candidates: &Candidates,
    rust_candidates: &Candidates,
    derive: &dyn Fn(&str, &Candidate) -> Option<String>,
) -> Comparison {
    compare_searches(
        expected,
        actual,
        &[Search {
            kotlin: kotlin_candidates,
            rust: rust_candidates,
            derive,
            clicks: &MENU_CLICKS,
            once: true,
        }],
    )
}

struct FixedFinder(Match);

impl BattleMenuFinder for FixedFinder {
    fn find_battle_menu(&self, _search: Region) -> Option<Match> {
        Some(self.0)
    }
}

pub fn battle_menu_derivations(recipe_text: &str) -> impl Fn(&str, &Candidate) -> Option<String> {
    let host = Host::new(recipe_text);
    move |step: &str, candidate: &Candidate| {
        with_harness(&host, |r| {
            let search = r
                .fgo
                .locations
                .battle
                .master
                .battle_menu_search_region()
                .ok()?;
            let template = r.host.images.get(Images::BattleMenu, None).ok()?;
            let in_crop = Region::new(
                candidate.x,
                candidate.y,
                template.width(),
                template.height(),
            )
            .ok()?;
            let found = r.transform.image_to_script(in_crop).ok()? + search.location();
            let master = MasterLocations::new(
                r.transforms.clone(),
                Box::new(FixedFinder(Match::new(found, candidate.score))),
            )
            .ok()?;
            let words: Vec<&str> = step.split(' ').collect();
            let screen = |l: Location| {
                r.transform
                    .to_screen_location(l)
                    .ok()
                    .map(|s| format!("{},{}", s.x, s.y))
            };
            match words.as_slice() {
                ["click", "locateMaster", skill] => {
                    screen(master.locate_master(master_of(skill)?).ok()?)
                }
                ["click", "masterSkillOpenClick"] => screen(master.master_skill_open_click().ok()?),
                ["locateMaster", skill] => {
                    let l = master.locate_master(master_of(skill)?).ok()?;
                    Some(format!("{},{}", l.x, l.y))
                }
                ["stageCountRegion"] => {
                    let region = master.stage_count_region().ok()?;
                    Some(format!(
                        "{},{},{},{}",
                        region.x(),
                        region.y(),
                        region.width(),
                        region.height()
                    ))
                }
                ["masterSkillOpenClick"] => {
                    let l = master.master_skill_open_click().ok()?;
                    Some(format!("{},{}", l.x, l.y))
                }
                _ => None,
            }
        })
    }
}

pub fn close_derivations(recipe_text: &str) -> impl Fn(&str, &Candidate) -> Option<String> {
    let host = Host::new(recipe_text);
    move |step: &str, candidate: &Candidate| {
        if step != "click close" {
            return None;
        }
        with_harness(&host, |r| {
            let search = r.fgo.locations.battle.shuffle_np_shortage_region;
            let template = r.host.images.get(Images::Close, None).ok()?;
            let in_crop = Region::new(
                candidate.x,
                candidate.y,
                template.width(),
                template.height(),
            )
            .ok()?;
            let found = r.transform.image_to_script(in_crop).ok()? + search.location();
            let at = r.transform.to_screen_location(found.center()).ok()?;
            Some(format!("{},{}", at.x, at.y))
        })
    }
}

fn master_of(name: &str) -> Option<Master> {
    match name {
        "A" => Some(Master::A),
        "B" => Some(Master::B),
        "C" => Some(Master::C),
        _ => None,
    }
}

pub fn no_derivation(_step: &str, _candidate: &Candidate) -> Option<String> {
    None
}

pub fn differences(expected: &[String], actual: &[String]) -> Vec<String> {
    compare(expected, actual, &Vec::new(), &Vec::new(), &no_derivation).failures
}
