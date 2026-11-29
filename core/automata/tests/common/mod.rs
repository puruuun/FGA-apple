#![allow(dead_code, clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::cell::{Cell, RefCell};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use automata::pattern::Matches;
use automata::{
    AutomataError, AutomataResult, Clock, ColorManager, CompareBy, ExitManager, GameAreaManager,
    GestureService, HighlightColor, ImageMatcher, Location, Match, OcrService, OcrText, Pattern,
    PlatformImpl, PlatformPrefs, RealClicker, RealHighlighter, RealImageMatcher, RealScale,
    RealSwiper, RealTransformer, RealWaiter, Region, Screenshot, ScreenshotManager,
    ScreenshotService, ScriptControl, Size, Sleep, StandardAutomataApi, Swiper, TextLineOcrOptions,
};

pub const FRAME_WIDTH: i32 = 1344;
pub const FRAME_HEIGHT: i32 = 720;
pub const GAME_X_IN_FRAME: i32 = 32;
const MS: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub tag: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FakePattern {
    pub width: i32,
    pub height: i32,
    pub tag: String,
    pub items: Vec<Item>,
    pub level: u8,
}

impl FakePattern {
    pub fn template(tag: &str, width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            tag: tag.to_owned(),
            items: Vec::new(),
            level: 128,
        }
    }

    pub fn frame(level: u8, items: &[(&FakePattern, i32, i32, f64)]) -> Self {
        Self {
            width: FRAME_WIDTH,
            height: FRAME_HEIGHT,
            tag: "frame".to_owned(),
            items: items
                .iter()
                .map(|(template, x, y, score)| Item {
                    tag: template.tag.clone(),
                    x: x + GAME_X_IN_FRAME,
                    y: *y,
                    width: template.width,
                    height: template.height,
                    score: *score,
                })
                .collect(),
            level,
        }
    }
}

impl Pattern for FakePattern {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn tag(&self) -> &str {
        &self.tag
    }

    fn set_tag(&mut self, tag: &str) {
        self.tag = tag.to_owned();
    }

    fn resize(&self, _size: Size) -> AutomataResult<Self> {
        Err(AutomataError::Unsupported("resize"))
    }

    fn resize_into(&self, _target: &mut Self, _size: Size) -> AutomataResult<()> {
        Err(AutomataError::Unsupported("resize"))
    }

    fn find_matches<'a>(
        &'a self,
        template: &'a Self,
        similarity: f64,
    ) -> AutomataResult<Matches<'a>> {
        if template.width > self.width || template.height > self.height {
            return Ok(Box::new(std::iter::empty()));
        }
        let mut found: Vec<&Item> = self
            .items
            .iter()
            .filter(|item| {
                item.tag == template.tag
                    && item.width == template.width
                    && item.height == template.height
                    && item.score >= similarity
            })
            .collect();
        found.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then(a.y.cmp(&b.y))
                .then(a.x.cmp(&b.x))
        });
        Ok(Box::new(found.into_iter().map(|item| {
            Ok(Match::new(
                Region::new(item.x, item.y, item.width, item.height)?,
                item.score,
            ))
        })))
    }

    fn crop(&self, region: Region) -> AutomataResult<Self> {
        let clipped = Region::new(0, 0, self.width, self.height)?.clip(&region)?;
        Ok(Self {
            width: clipped.width(),
            height: clipped.height(),
            tag: self.tag.clone(),
            items: self
                .items
                .iter()
                .filter(|item| {
                    item.x >= clipped.x()
                        && item.y >= clipped.y()
                        && item.x + item.width <= clipped.right()
                        && item.y + item.height <= clipped.bottom()
                })
                .map(|item| Item {
                    x: item.x - clipped.x(),
                    y: item.y - clipped.y(),
                    ..item.clone()
                })
                .collect(),
            level: self.level,
        })
    }

    fn save(&self, _stream: &mut dyn Write) -> AutomataResult<()> {
        Err(AutomataError::Unsupported("save"))
    }

    fn copy(&self) -> AutomataResult<Self> {
        Ok(self.clone())
    }

    fn threshold(&self, value: f64) -> AutomataResult<Self> {
        Ok(Self {
            tag: format!("{}[threshold={}]", self.tag, kotlin_double(value)),
            ..self.clone()
        })
    }

    fn is_white(&self) -> AutomataResult<bool> {
        Ok(self.level >= 200)
    }

    fn is_black(&self) -> AutomataResult<bool> {
        Ok(self.level <= 55)
    }

    fn flood_fill(
        &mut self,
        _x: f64,
        _y: f64,
        _max_diff: f64,
        _new_value: f64,
    ) -> AutomataResult<&mut Self> {
        Err(AutomataError::Unsupported("floodFill"))
    }

    fn fill_text(&self) -> AutomataResult<Self> {
        Ok(Self {
            tag: String::new(),
            items: Vec::new(),
            ..self.clone()
        })
    }

    fn mean_color(&self) -> AutomataResult<Option<automata::MeanColor>> {
        Ok(None)
    }

    fn gray_pixels(&self) -> AutomataResult<Option<Vec<u8>>> {
        Ok(None)
    }
}

pub fn kotlin_double(value: f64) -> String {
    format!("{value:?}")
}

#[derive(Debug, Clone)]
pub struct Config {
    pub frames: Vec<FakePattern>,
    pub screenshot_cost_ms: u64,
    pub click_cost_ms: u64,
    pub swipe_cost_ms: u64,
    pub scroll_cost_ms: u64,
    pub ocr_cost_ms: u64,
    pub exit_at_ms: Option<u64>,
    pub pause_ms: Option<(u64, u64)>,
    pub debug_mode: bool,
    pub min_similarity: f64,
    pub wait_multiplier: f64,
    pub swipe_multiplier: f64,
    pub ocr_text: String,
    pub failing_screenshot: Option<usize>,
    pub spurious_wakes: u32,
    pub record_game_area: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            frames: vec![FakePattern::frame(128, &[])],
            screenshot_cost_ms: 40,
            click_cost_ms: 120,
            swipe_cost_ms: 400,
            scroll_cost_ms: 600,
            ocr_cost_ms: 15,
            exit_at_ms: None,
            pause_ms: None,
            debug_mode: true,
            min_similarity: 0.8,
            wait_multiplier: 1.0,
            swipe_multiplier: 1.0,
            ocr_text: "text".to_owned(),
            failing_screenshot: None,
            spurious_wakes: 0,
            record_game_area: false,
        }
    }
}

pub struct FakeHost<'c> {
    config: Config,
    now: Cell<u64>,
    trace: RefCell<Vec<String>>,
    next_frame: Cell<usize>,
    spurious_wakes: Cell<u32>,
    color: &'c ColorManager,
}

impl<'c> FakeHost<'c> {
    pub fn new(config: Config, color: &'c ColorManager) -> Self {
        let spurious_wakes = Cell::new(config.spurious_wakes);
        Self {
            config,
            now: Cell::new(0),
            trace: RefCell::new(Vec::new()),
            next_frame: Cell::new(0),
            spurious_wakes,
            color,
        }
    }

    fn record(&self, event: String) {
        self.trace
            .borrow_mut()
            .push(format!("{} {event}", self.now.get()));
    }

    fn advance(&self, nanos: u64) {
        self.now.set(self.now.get() + nanos);
    }

    fn exit_at(&self) -> Option<u64> {
        self.config.exit_at_ms.map(|ms| ms * MS)
    }

    fn pause(&self) -> Option<(u64, u64)> {
        self.config.pause_ms.map(|(from, to)| (from * MS, to * MS))
    }

    pub fn push(&self, line: String) {
        self.trace.borrow_mut().push(line);
    }

    pub fn take_trace(&self) -> Vec<String> {
        std::mem::take(&mut *self.trace.borrow_mut())
    }
}

fn location(l: Location) -> String {
    format!("{},{}", l.x, l.y)
}

fn region(r: Region) -> String {
    format!("{},{},{},{}", r.x(), r.y(), r.width(), r.height())
}

pub fn found(m: &Match) -> String {
    format!("{}@{}", region(m.region), kotlin_double(m.score))
}

impl ScreenshotService<FakePattern> for FakeHost<'_> {
    fn take_screenshot(&self) -> AutomataResult<Screenshot<'_, FakePattern>> {
        let index = self.next_frame.get().min(self.config.frames.len() - 1);
        self.next_frame.set(self.next_frame.get() + 1);
        let color = self.color.is_color();
        if self.config.failing_screenshot == Some(index) {
            self.record(format!("screenshot {index} color={color} failed"));
            self.advance(self.config.screenshot_cost_ms * MS);
            return Err(AutomataError::Platform("screenshot failed".to_owned()));
        }
        self.record(format!("screenshot {index} color={color}"));
        self.advance(self.config.screenshot_cost_ms * MS);
        Ok(Screenshot::Owned(self.config.frames[index].clone()))
    }
}

impl GestureService for FakeHost<'_> {
    fn swipe(&self, start: Location, end: Location) -> AutomataResult<()> {
        self.record(format!("swipe {} {}", location(start), location(end)));
        self.advance(self.config.swipe_cost_ms * MS);
        Ok(())
    }

    fn scroll(&self, start: Location, end: Location) -> AutomataResult<()> {
        self.record(format!("scroll {} {}", location(start), location(end)));
        self.advance(self.config.scroll_cost_ms * MS);
        Ok(())
    }

    fn click(&self, at: Location, times: i32) -> AutomataResult<()> {
        self.record(format!("click {} x{times}", location(at)));
        self.advance(self.config.click_cost_ms * MS);
        Ok(())
    }
}

impl Clock for FakeHost<'_> {
    fn now(&self) -> Duration {
        Duration::from_nanos(self.now.get())
    }

    fn sleep(&self, duration: Duration) -> AutomataResult<Sleep> {
        let nanos = u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX);
        if let Some(exit_at) = self.exit_at()
            && exit_at < self.now.get() + nanos
        {
            self.record(format!("sleep {nanos} interrupted"));
            self.now.set(exit_at);
            return Ok(Sleep::ExitRequested);
        }
        self.record(format!("sleep {nanos}"));
        self.advance(nanos);
        Ok(Sleep::Elapsed)
    }
}

impl ScriptControl for FakeHost<'_> {
    fn is_exit_requested(&self) -> bool {
        self.exit_at()
            .is_some_and(|exit_at| self.now.get() >= exit_at)
    }

    fn is_paused(&self) -> bool {
        let now = self.now.get();
        self.pause()
            .is_some_and(|(from, to)| now >= from && now < to)
    }

    fn wait_while_paused(&self) -> AutomataResult<()> {
        let Some((_, to)) = self.pause() else {
            return Ok(());
        };
        if self.spurious_wakes.get() > 0 {
            self.spurious_wakes.set(self.spurious_wakes.get() - 1);
            return Ok(());
        }
        self.record("paused".to_owned());
        match self.exit_at() {
            Some(exit_at) if exit_at < to => {
                self.now.set(self.now.get().max(exit_at));
                self.record("exit while paused".to_owned());
            }
            _ => {
                self.now.set(to);
                self.record("resumed".to_owned());
            }
        }
        Ok(())
    }
}

impl PlatformPrefs for FakeHost<'_> {
    fn debug_mode(&self) -> bool {
        self.config.debug_mode
    }

    fn min_similarity(&self) -> f64 {
        self.config.min_similarity
    }

    fn wait_multiplier(&self) -> f64 {
        self.config.wait_multiplier
    }

    fn swipe_multiplier(&self) -> f64 {
        self.config.swipe_multiplier
    }
}

impl PlatformImpl<FakePattern> for FakeHost<'_> {
    fn window_region(&self) -> Region {
        Region::new(0, 0, 1680, 900).unwrap()
    }

    fn can_long_swipe(&self) -> bool {
        true
    }

    fn prefs(&self) -> &dyn PlatformPrefs {
        self
    }

    fn get_resizable_blank_pattern(&self) -> AutomataResult<FakePattern> {
        Ok(FakePattern::template("", 1, 1))
    }

    fn highlight(
        &self,
        region_on_screen: Region,
        duration: Duration,
        color: HighlightColor,
    ) -> AutomataResult<()> {
        self.record(format!(
            "highlight {} {color:?} {}",
            region(region_on_screen),
            duration.as_nanos()
        ));
        Ok(())
    }
}

impl OcrService<FakePattern> for FakeHost<'_> {
    fn detect_text(&self, pattern: &FakePattern) -> AutomataResult<String> {
        self.record(format!(
            "ocr tag={} {}x{}",
            pattern.tag, pattern.width, pattern.height
        ));
        self.advance(self.config.ocr_cost_ms * MS);
        Ok(self.config.ocr_text.clone())
    }

    fn detect_text_line(
        &self,
        _pattern: &FakePattern,
        _options: &TextLineOcrOptions,
    ) -> AutomataResult<OcrText> {
        Err(AutomataError::Unsupported("detectTextLine"))
    }
}

pub struct FixedGameArea;

impl GameAreaManager for FixedGameArea {
    fn script_dimension(&self) -> CompareBy {
        CompareBy::Height(1440)
    }

    fn compare_dimension(&self) -> CompareBy {
        CompareBy::Height(720)
    }

    fn game_area(&self) -> Region {
        Region::new(40, 0, 1600, 900).unwrap()
    }
}

pub struct RecordingArea<'h, 'c> {
    host: &'h FakeHost<'c>,
}

impl GameAreaManager for RecordingArea<'_, '_> {
    fn script_dimension(&self) -> CompareBy {
        CompareBy::Height(1440)
    }

    fn compare_dimension(&self) -> CompareBy {
        CompareBy::Height(720)
    }

    fn game_area(&self) -> Region {
        self.host.record("game area".to_owned());
        Region::new(40, 0, 1600, 900).unwrap()
    }
}

pub struct Ctx<'r, 'a> {
    pub api: &'r StandardAutomataApi<'a, FakePattern>,
    pub matcher: &'r dyn ImageMatcher<FakePattern>,
    pub swiper: &'r dyn Swiper,
    host: &'a FakeHost<'a>,
}

impl Ctx<'_, '_> {
    pub fn out(&self, label: &str, value: impl std::fmt::Display) -> AutomataResult<()> {
        self.host.push(format!("= {label} {value}"));
        Ok(())
    }
}

pub fn matches(found_matches: &[Match]) -> String {
    format!(
        "[{}]",
        found_matches
            .iter()
            .map(found)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

pub fn optional(found_match: Option<Match>) -> String {
    found_match.map_or_else(|| "none".to_owned(), |m| found(&m))
}

pub fn pattern(p: &FakePattern) -> String {
    format!("pattern {} {}x{}", p.tag, p.width, p.height)
}

pub fn run(config: Config, body: impl FnOnce(&Ctx) -> AutomataResult<()>) -> Vec<String> {
    let color = ColorManager::new();
    let record_game_area = config.record_game_area;
    let host = FakeHost::new(config, &color);
    let fixed = FixedGameArea;
    let recording = RecordingArea { host: &host };
    let game_area: &dyn GameAreaManager = if record_game_area { &recording } else { &fixed };
    let scale = RealScale::new(game_area);
    let transform = RealTransformer::new(game_area, &scale);
    let exit_manager = ExitManager::new(&host, &host);
    let screenshot_manager = ScreenshotManager::new(game_area, &host, &scale);
    let highlight = RealHighlighter::new(&exit_manager, &host, &transform);
    let wait = RealWaiter::new(&host, &exit_manager);
    let click = RealClicker::new(&host, &exit_manager, &transform);
    let matcher = RealImageMatcher::new(
        &exit_manager,
        &screenshot_manager,
        &host,
        &wait,
        &highlight,
        &transform,
        &host,
    );
    let api = StandardAutomataApi::new(
        &screenshot_manager,
        &highlight,
        &click,
        &matcher,
        &transform,
        &color,
        &wait,
        &host,
    );
    let swiper = RealSwiper::new(&host, &host, &transform);
    let ctx = Ctx {
        api: &api,
        matcher: &matcher,
        swiper: &swiper,
        host: &host,
    };
    let ending = match body(&ctx) {
        Ok(()) => "= end".to_owned(),
        Err(AutomataError::ScriptAbort(_)) => "= abort".to_owned(),
        Err(e) => format!("= error {e}"),
    };
    let mut trace = host.take_trace();
    trace.push(ending);
    trace
}

pub fn traces_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../testdata/traces")
}

pub fn expected(name: &str) -> Vec<String> {
    let path = traces_dir().join(format!("{name}.txt"));
    let text =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    text.lines().map(str::to_owned).collect()
}

pub fn check(name: &str, actual: Vec<String>) {
    let expected = expected(name);
    if actual != expected {
        let mut report = String::new();
        let longest = actual.len().max(expected.len());
        for i in 0..longest {
            let a = actual.get(i).map_or("<none>", String::as_str);
            let e = expected.get(i).map_or("<none>", String::as_str);
            let mark = if a == e { " " } else { "!" };
            report.push_str(&format!("{mark} {i:3} rust: {a}\n          kotlin: {e}\n"));
        }
        panic!("trace {name} differs from Kotlin\n{report}");
    }
}
