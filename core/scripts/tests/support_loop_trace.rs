#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/fakes.rs"]
mod fakes;

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use automata::{
    AutomataApi, AutomataError, AutomataResult, Clock, Location, Match, Pattern, Region, Sleep,
    VisionPattern,
};
use scripts::enums::game_server_enum::GameServers;
use scripts::enums::support_class::SupportClass;
use scripts::fgo_automata_api::FgoAutomataApi;
use scripts::i_script_messages::{IScriptMessages, ScriptLog, ScriptNotify};
use scripts::modules::connection_retry::ConnectionRetry;
use scripts::modules::support_class_picker::SupportClassPicker;
use scripts::modules::support_screen::SupportScreen;
use scripts::modules::support_screen_refresher::SupportScreenRefresher;
use scripts::modules::support_selection_loop::SupportSelectionLoop;
use scripts::modules::unsupported_settings::SupportedConfig;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::prefs::support_preferences_common::SupportPreferencesCommon;
use scripts::script_error::{ScriptError, ScriptResult};
use scripts::support_selection::manual_support_selection::ManualSupportSelection;
use scripts::support_selection::support_selection_provider::SupportSelectionProvider;
use scripts::support_selection::support_selection_result::SupportSelectionResult;

const MS: u64 = 1_000_000;

#[derive(Debug, Clone)]
struct Segment {
    kind: char,
    ms: u64,
}

#[derive(Debug, Clone)]
struct Episode {
    refresh: bool,
    final_state: char,
    segments: Vec<Segment>,
}

#[derive(Debug, Clone)]
struct Select {
    idle: u64,
    results: Vec<char>,
}

#[derive(Debug, Clone)]
struct Case {
    header: String,
    swipes: i32,
    updates: i32,
    support_class: String,
    also_all: bool,
    episodes: Vec<Episode>,
    selects: Vec<Select>,
    trace: Vec<String>,
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ')
        .find_map(|word| word.strip_prefix(&format!("{key}=")))
        .unwrap_or_else(|| panic!("{key} missing in {line}"))
}

fn cases() -> Vec<Case> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/traces/support_loop.txt");
    let text = fs::read_to_string(&path).unwrap();
    let mut lines = text.lines();
    let mut cases = Vec::new();
    while let Some(header) = lines.next() {
        assert!(header.starts_with("case "), "{header}");
        let mut case = Case {
            header: header.to_string(),
            swipes: field(header, "swipes").parse().unwrap(),
            updates: field(header, "updates").parse().unwrap(),
            support_class: field(header, "class").to_string(),
            also_all: field(header, "alsoAll") == "true",
            episodes: Vec::new(),
            selects: Vec::new(),
            trace: Vec::new(),
        };
        for line in lines.by_ref() {
            if line == "trace" {
                break;
            }
            if line.starts_with("episode ") {
                let segs = field(line, "segs");
                let segments = if segs == "-" {
                    Vec::new()
                } else {
                    segs.split(',')
                        .map(|seg| match seg.split_once(':') {
                            Some((kind, ms)) => Segment {
                                kind: kind.chars().next().unwrap(),
                                ms: ms.parse().unwrap(),
                            },
                            None => Segment { kind: 'R', ms: 0 },
                        })
                        .collect()
                };
                case.episodes.push(Episode {
                    refresh: field(line, "refresh") == "true",
                    final_state: field(line, "final").chars().next().unwrap(),
                    segments,
                });
            } else if line.starts_with("select ") {
                case.selects.push(Select {
                    idle: field(line, "idle").parse().unwrap(),
                    results: field(line, "results")
                        .split(',')
                        .map(|r| r.chars().next().unwrap())
                        .collect(),
                });
            } else {
                panic!("unexpected {line}");
            }
        }
        for line in lines.by_ref() {
            if line == "end" {
                break;
            }
            case.trace.push(line.to_string());
        }
        cases.push(case);
    }
    cases
}

#[derive(Default)]
struct VirtualClock {
    now: Cell<u64>,
}

impl Clock for VirtualClock {
    fn now(&self) -> Duration {
        Duration::from_nanos(self.now.get())
    }

    fn sleep(&self, _duration: Duration) -> AutomataResult<Sleep> {
        panic!("the support loop does not sleep on the clock")
    }
}

struct World {
    case: Case,
    clock: Rc<VirtualClock>,
    out: RefCell<Vec<String>>,
    episode_index: Cell<i64>,
    seg_index: Cell<usize>,
    seg_start: Cell<u64>,
}

impl World {
    fn now(&self) -> u64 {
        self.clock.now.get()
    }

    fn line(&self, text: impl AsRef<str>) {
        let mut out = self.out.borrow_mut();
        out.push(format!("{} {}", self.now(), text.as_ref()));
        assert!(out.len() <= 20000, "{}: no end", self.case.header);
    }

    fn advance(&self, ns: u64) {
        self.clock.now.set(self.now() + ns);
    }

    fn episode(&self) -> &Episode {
        let last = self.case.episodes.len() - 1;
        let index = usize::try_from(self.episode_index.get()).unwrap().min(last);
        &self.case.episodes[index]
    }

    fn start_episode(&self) {
        self.episode_index.set(self.episode_index.get() + 1);
        self.seg_index.set(0);
        self.seg_start.set(self.now());
    }

    fn state(&self) -> char {
        let segments = &self.episode().segments;
        while self.seg_index.get() < segments.len() {
            let segment = &segments[self.seg_index.get()];
            if segment.kind == 'R' || self.now() < self.seg_start.get() + segment.ms * MS {
                break;
            }
            self.seg_start.set(self.seg_start.get() + segment.ms * MS);
            self.seg_index.set(self.seg_index.get() + 1);
        }
        match segments.get(self.seg_index.get()) {
            Some(segment) => segment.kind,
            None => self.episode().final_state,
        }
    }

    fn dismiss_retry(&self) {
        if self.state() == 'R' {
            self.seg_index.set(self.seg_index.get() + 1);
            self.seg_start.set(self.now());
        }
    }
}

struct FakeScreen<'w> {
    world: &'w World,
}

impl SupportScreen for FakeScreen<'_> {
    fn scroll_down(&self) -> ScriptResult<()> {
        self.world.line("scrollDown");
        self.world.advance(400 * MS);
        Ok(())
    }

    fn scroll_to_top(&self) -> ScriptResult<()> {
        self.world.line("scrollToTop");
        self.world.advance(120 * MS);
        Ok(())
    }

    fn click(&self, support_class: SupportClass) -> ScriptResult<()> {
        self.world.line(format!("class {support_class:?}"));
        self.world.advance(120 * MS);
        Ok(())
    }

    fn delay(&self, duration: Duration) -> ScriptResult<()> {
        let ns = u64::try_from(duration.as_nanos()).unwrap();
        self.world.line(format!("delay {ns}"));
        self.world.advance(ns);
        Ok(())
    }

    fn refresh(&self) -> ScriptResult<()> {
        self.world.line("refresh");
        self.world.advance(1000 * MS);
        self.world.start_episode();
        Ok(())
    }

    fn refresh_available(&self) -> ScriptResult<bool> {
        let shown = self.world.episode().refresh;
        self.world.line(format!("refreshAvailable {shown}"));
        Ok(shown)
    }

    fn is_any_dialog_open(&self) -> ScriptResult<bool> {
        let open = matches!(self.world.state(), 'D' | 'R');
        self.world.line(format!("dialog {open}"));
        Ok(open)
    }

    fn no_supports_present(&self) -> ScriptResult<bool> {
        let none = self.world.state() == 'N';
        self.world.line(format!("noSupports {none}"));
        Ok(none)
    }

    fn some_supports_present(&self) -> ScriptResult<bool> {
        let some = self.world.state() == 'S';
        self.world.line(format!("someSupports {some}"));
        Ok(some)
    }

    fn is_list_loaded(&self) -> ScriptResult<bool> {
        let loaded = matches!(self.world.state(), 'N' | 'S');
        self.world.line(format!("listLoaded {loaded}"));
        Ok(loaded)
    }
}

struct RetryApi<'w> {
    world: &'w World,
    retry_region: Region,
}

impl AutomataApi for RetryApi<'_> {
    type Pattern = VisionPattern;

    fn get_pattern(&self, _region: Region, _tag: &str) -> AutomataResult<VisionPattern> {
        panic!("get_pattern")
    }
    fn use_same_snap_in<T, E: From<AutomataError>>(
        &self,
        _block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        panic!("use_same_snap_in")
    }
    fn use_color<T, E: From<AutomataError>>(
        &self,
        _block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        panic!("use_color")
    }
    fn wait(&self, duration: Duration, apply_multiplier: bool) -> AutomataResult<()> {
        let ns = u64::try_from(duration.as_nanos()).unwrap();
        self.world.line(format!("wait {ns} {apply_multiplier}"));
        self.world.advance(ns);
        Ok(())
    }
    fn click(&self, location: Location, _times: i32) -> AutomataResult<()> {
        assert_eq!(location, self.retry_region.center());
        self.world.line("retryTap");
        self.world.dismiss_retry();
        self.world.advance(120 * MS);
        Ok(())
    }
    fn exists(
        &self,
        region: Region,
        image: &VisionPattern,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        assert_eq!(
            (region, image.tag(), timeout, similarity),
            (self.retry_region, "Retry", Duration::ZERO, None)
        );
        let visible = self.world.state() == 'R';
        self.world.line(format!("retryVisible {visible}"));
        Ok(visible)
    }
    fn wait_vanish(
        &self,
        _region: Region,
        _image: &VisionPattern,
        _timeout: Duration,
        _similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        panic!("wait_vanish")
    }
    fn find_all(
        &self,
        _region: Region,
        _pattern: &VisionPattern,
        _similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>> {
        panic!("find_all")
    }
    fn is_white(&self, _region: Region) -> AutomataResult<bool> {
        panic!("is_white")
    }
    fn is_black(&self, _region: Region) -> AutomataResult<bool> {
        panic!("is_black")
    }
    fn detect_text(&self, _region: Region, _outlined_text: bool) -> AutomataResult<String> {
        panic!("detect_text")
    }
    fn exists_map(
        &self,
        _items: &[(&VisionPattern, Region)],
        _timeout: Duration,
        _similarity: Option<f64>,
        _require_all: bool,
    ) -> AutomataResult<bool> {
        panic!("exists_map")
    }
}

struct Messages<'w> {
    world: &'w World,
}

impl IScriptMessages for Messages<'_> {
    fn notify(&self, action: ScriptNotify) {
        match action {
            ScriptNotify::SupportListUpdatingIn(time) => self
                .world
                .line(format!("notify SupportListUpdatingIn {}", time.as_nanos())),
            other => self.world.line(format!("notify {other:?}")),
        }
    }

    fn log(&self, item: ScriptLog) {
        self.world.line(format!("log {item:?}"));
    }
}

struct Scripted<'w> {
    world: &'w World,
    results: Vec<char>,
    index: usize,
}

impl SupportSelectionProvider for Scripted<'_> {
    fn select(&mut self) -> ScriptResult<SupportSelectionResult> {
        let result = self.results[self.index.min(self.results.len() - 1)];
        self.index += 1;
        self.world.line(format!("select {result}"));
        match result {
            'R' => Ok(SupportSelectionResult::Refresh),
            'S' => Ok(SupportSelectionResult::ScrollDown),
            'E' => Ok(SupportSelectionResult::EarlyRefresh),
            'D' => Ok(SupportSelectionResult::Done),
            _ => ManualSupportSelection.select(),
        }
    }
}

fn config(case: &Case) -> BattleConfig {
    let json = format!(
        r#"{{"autoskill_support_class": "{}", "also_check_all": {}}}"#,
        case.support_class, case.also_all
    );
    BattleConfig::from_store("", &BattleConfigFile::decode(&json).unwrap())
}

fn error_name(error: &ScriptError) -> String {
    match error {
        ScriptError::BattleExit(reason) => format!("{reason:?}"),
        other => format!("{other}"),
    }
}

fn run(case: &Case) -> Vec<String> {
    let world = World {
        case: case.clone(),
        clock: Rc::new(VirtualClock::default()),
        out: RefCell::new(Vec::new()),
        episode_index: Cell::new(-1),
        seg_index: Cell::new(0),
        seg_start: Cell::new(0),
    };
    let config = config(case);
    assert_eq!(
        format!("{:?}", config.support.support_class),
        case.support_class
    );
    let transforms = fakes::TestTransforms::of_width(2560);
    let locations = fakes::locations(
        &transforms,
        Box::new(fakes::CountingFinder {
            searches: Rc::new(Cell::new(0)),
        }),
    );
    let api = RetryApi {
        world: &world,
        retry_region: locations.retry_region,
    };
    let prefs = fakes::prefs(|_| {});
    let images = fakes::NamedImages::default();
    let messages = Messages { world: &world };
    let fgo = FgoAutomataApi::new(&api, &prefs, &images, &locations, &messages);
    let screen = FakeScreen { world: &world };
    let common = SupportPreferencesCommon {
        mlb_similarity: 0.7,
        swipes_per_update: case.swipes,
        max_updates: case.updates,
    };
    let picker = SupportClassPicker::new(
        &screen,
        SupportedConfig::check(&config, GameServers::DEFAULT).unwrap(),
    );
    let clock: Rc<dyn Clock> = world.clock.clone();
    let refresher =
        SupportScreenRefresher::new(&fgo, &screen, ConnectionRetry::new(), picker, clock);
    for select in &case.selects {
        world.advance(select.idle * MS);
        world.start_episode();
        world
            .out
            .borrow_mut()
            .push(format!("= enter {}", select.idle));
        let support_loop = SupportSelectionLoop::new(&screen, common, &refresher, picker);
        let mut provider = Scripted {
            world: &world,
            results: select.results.clone(),
            index: 0,
        };
        let line = match support_loop.select(&mut provider) {
            Ok(found) => format!("= select {found}"),
            Err(error) => format!("= select error {}", error_name(&error)),
        };
        world.out.borrow_mut().push(line);
    }
    world.out.into_inner()
}

#[test]
fn the_support_loop_matches_the_kotlin_trace_in_every_case() {
    let cases = cases();
    assert_eq!(cases.len(), 300);
    for case in &cases {
        let actual = run(case);
        for (index, (expected, got)) in case.trace.iter().zip(&actual).enumerate() {
            assert_eq!(got, expected, "{} line {}", case.header, index + 1);
        }
        assert_eq!(actual.len(), case.trace.len(), "{}", case.header);
    }
}
