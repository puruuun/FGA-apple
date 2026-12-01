#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/fakes.rs"]
mod fakes;

use std::cell::{Cell, RefCell};
use std::time::Duration;

use automata::{
    AutomataApi, AutomataError, AutomataResult, Location, Match, Pattern, Region, VisionPattern,
};
use fakes::{Logs, NamedImages, TestTransforms, locations};
use scripts::entrypoints::auto_battle::ExitReason;
use scripts::enums::game_server_enum::{En, GameServer, Jp};
use scripts::fgo_automata_api::FgoAutomataApi;
use scripts::images::Images;
use scripts::locations::locations::Locations;
use scripts::modules::party_selection::PartySelection;
use scripts::modules::quest_item_reader::{Kind, View};
use scripts::modules::quest_items::QuestItems;
use scripts::modules::quest_launch::QuestLaunch;
use scripts::modules::unsupported_settings::SupportedRun;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::prefs::i_added_feature_tuning::QuestTuning;
use scripts::prefs::per_server_config_prefs::PerServerConfigPrefs;
use scripts::prefs::pref_maker::PrefStore;
use scripts::prefs::preferences::{Preferences, PrefsCore};
use scripts::script_error::{ScriptError, ScriptResult};

#[derive(Default)]
struct State {
    storm: bool,
    tea: bool,
    modal: bool,
    native_heading_only: bool,
    absent: bool,
    hide_state: bool,
    hide_icon: bool,
    ambiguous_state: bool,
    ambiguous_icon: bool,
    ignore_taps: bool,
    ignore_restore: bool,
    ignore_close: bool,
    partial_dialog: bool,
    wrong_after_close: bool,
    settle_frames: i32,
    frames_until_change: i32,
    pending: Option<Change>,
}

#[derive(Clone, Copy)]
enum Change {
    Main,
    Storm,
    Tea,
    Close,
}

struct Fixture {
    dialog_mode: bool,
    kind: Kind,
    main: Region,
    left: Region,
    right: Region,
    heading: Region,
    close: Region,
    quest: Location,
    state: RefCell<State>,
    trace: RefCell<Vec<String>>,
    waits: RefCell<Vec<(Duration, bool)>>,
    snapshots: Cell<u32>,
    snapshot: Cell<bool>,
    matches: RefCell<Vec<(&'static str, Region, Option<f64>)>>,
}

fn hit(region: Region) -> Match {
    Match {
        region: Region::new(region.x() + 40, region.y() + 20, 60, 40).unwrap(),
        score: 0.98,
    }
}

impl Fixture {
    fn new(dialog_mode: bool, kind: Kind, locations: &Locations<'_>) -> Self {
        let q = &locations.quest_items;
        Fixture {
            dialog_mode,
            kind,
            main: q.main_control,
            left: q.storm_pod_control,
            right: q.teapot_control,
            heading: q.dialog_heading,
            close: q.dialog_close,
            quest: locations.menu_start_quest_click,
            state: RefCell::new(State::default()),
            trace: RefCell::new(Vec::new()),
            waits: RefCell::new(Vec::new()),
            snapshots: Cell::new(0),
            snapshot: Cell::new(false),
            matches: RefCell::new(Vec::new()),
        }
    }

    fn on_state(&self, region: Region) -> Option<bool> {
        let s = self.state.borrow();
        if region == self.main && !s.absent && !s.modal && !s.hide_state {
            Some(if self.kind == Kind::StormPod {
                s.storm
            } else {
                s.tea
            })
        } else if region == self.left && s.modal {
            Some(s.storm)
        } else if region == self.right && s.modal {
            Some(s.tea)
        } else {
            None
        }
    }

    fn apply(&self, change: Change) {
        let mut s = self.state.borrow_mut();
        match change {
            Change::Main => {
                if self.dialog_mode {
                    s.modal = true;
                } else if self.kind == Kind::StormPod {
                    s.storm = !s.storm;
                } else {
                    s.tea = !s.tea;
                }
            }
            Change::Storm => s.storm = !s.storm,
            Change::Tea => s.tea = !s.tea,
            Change::Close => {
                s.modal = false;
                if s.wrong_after_close {
                    s.tea = !s.tea;
                }
            }
        }
    }

    fn change(&self, change: Change) {
        let settle = self.state.borrow().settle_frames;
        if settle == 0 {
            self.apply(change);
        } else {
            let mut s = self.state.borrow_mut();
            s.pending = Some(change);
            s.frames_until_change = settle;
        }
    }
}

impl AutomataApi for Fixture {
    type Pattern = VisionPattern;

    fn get_pattern(&self, _region: Region, _tag: &str) -> AutomataResult<VisionPattern> {
        Err(AutomataError::Unsupported("get_pattern"))
    }
    fn use_same_snap_in<T, E: From<AutomataError>>(
        &self,
        block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        assert!(!self.snapshot.get());
        let due = {
            let mut s = self.state.borrow_mut();
            let fire = s.pending.is_some() && s.frames_until_change <= 0;
            s.frames_until_change -= 1;
            if fire { s.pending.take() } else { None }
        };
        if let Some(change) = due {
            self.apply(change);
        }
        self.snapshots.set(self.snapshots.get() + 1);
        self.snapshot.set(true);
        let result = block();
        self.snapshot.set(false);
        result
    }
    fn use_color<T, E: From<AutomataError>>(
        &self,
        block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        block()
    }
    fn wait(&self, duration: Duration, apply_multiplier: bool) -> AutomataResult<()> {
        self.waits.borrow_mut().push((duration, apply_multiplier));
        Ok(())
    }
    fn click(&self, location: Location, _times: i32) -> AutomataResult<()> {
        assert!(
            !self.snapshot.get(),
            "Never click under a cached screenshot"
        );
        let (ignore_taps, ignore_restore, ignore_close) = {
            let s = self.state.borrow();
            (s.ignore_taps, s.ignore_restore, s.ignore_close)
        };
        if location == hit(self.main).region.center() {
            self.trace.borrow_mut().push("main".to_string());
            let mains = self.trace.borrow().iter().filter(|t| *t == "main").count();
            if !ignore_taps && !(ignore_restore && mains > 1) {
                self.change(Change::Main);
            }
        } else if location == hit(self.left).region.center() {
            self.trace.borrow_mut().push("storm".to_string());
            if !ignore_taps {
                self.change(Change::Storm);
            }
        } else if location == hit(self.right).region.center() {
            self.trace.borrow_mut().push("tea".to_string());
            if !ignore_taps {
                self.change(Change::Tea);
            }
        } else if location == hit(self.close).region.center() {
            self.trace.borrow_mut().push("close".to_string());
            if !ignore_close {
                self.change(Change::Close);
            }
        } else if location == self.quest {
            self.trace.borrow_mut().push("quest".to_string());
            assert!(!self.state.borrow().modal);
        } else {
            panic!("Unexpected click {location:?}");
        }
        Ok(())
    }
    fn exists(
        &self,
        region: Region,
        image: &VisionPattern,
        _timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        self.matches
            .borrow_mut()
            .push(("exists", region, similarity));
        assert!(
            self.snapshot.get(),
            "All state evidence must come from one fresh frame"
        );
        let s = self.state.borrow();
        let teapot = self.kind == Kind::Teapot;
        Ok(match image.tag() {
            "QuestItemDialog" => region == self.heading && s.modal && !s.native_heading_only,
            "QuestItemDialogKrNative" => region == self.heading && s.modal && s.native_heading_only,
            "QuestItemDialogClose" => region == self.close && s.modal && !s.partial_dialog,
            "QuestItemTeapot" => {
                region == self.main
                    && !s.absent
                    && !s.modal
                    && !s.hide_icon
                    && (teapot || s.ambiguous_icon)
            }
            "QuestItemStormPod" => {
                region == self.main
                    && !s.absent
                    && !s.modal
                    && !s.hide_icon
                    && (!teapot || s.ambiguous_icon)
            }
            _ => false,
        })
    }
    fn wait_vanish(
        &self,
        _region: Region,
        _image: &VisionPattern,
        _timeout: Duration,
        _similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        Err(AutomataError::Unsupported("wait_vanish"))
    }
    fn find_all(
        &self,
        region: Region,
        pattern: &VisionPattern,
        similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>> {
        self.matches
            .borrow_mut()
            .push(("findAll", region, similarity));
        assert!(self.snapshot.get());
        let on = self.on_state(region);
        let s = self.state.borrow();
        let found = match pattern.tag() {
            "QuestItemDialogClose" => region == self.close && s.modal && !s.partial_dialog,
            "QuestItemOn" | "QuestItemOnMain" => {
                on == Some(true) || (on.is_some() && s.ambiguous_state)
            }
            "QuestItemOff" | "QuestItemOffMain" => {
                on == Some(false) || (on.is_some() && s.ambiguous_state)
            }
            _ => false,
        };
        Ok(if found { vec![hit(region)] } else { Vec::new() })
    }
    fn is_white(&self, _region: Region) -> AutomataResult<bool> {
        Err(AutomataError::Unsupported("is_white"))
    }
    fn is_black(&self, _region: Region) -> AutomataResult<bool> {
        Err(AutomataError::Unsupported("is_black"))
    }
    fn detect_text(&self, _region: Region, _outlined_text: bool) -> AutomataResult<String> {
        Err(AutomataError::Unsupported("detect_text"))
    }
    fn exists_map(
        &self,
        _items: &[(&VisionPattern, Region)],
        _timeout: Duration,
        _similarity: Option<f64>,
        _require_all: bool,
    ) -> AutomataResult<bool> {
        Err(AutomataError::Unsupported("exists_map"))
    }
}

struct World {
    prefs: Preferences,
    images: NamedImages,
    locations: Locations<'static>,
    messages: Logs,
    config: BattleConfig,
}

impl World {
    fn new(server: GameServer, ignore: bool) -> Self {
        let mut core = PrefsCore::from_store(&PrefStore::new());
        core.ignore_quest_item_usage = ignore;
        World {
            prefs: Preferences::new(core, server, PerServerConfigPrefs::default()),
            images: NamedImages::default(),
            locations: locations(
                &TestTransforms::of_width(2560),
                Box::new(fakes::CountingFinder {
                    searches: std::rc::Rc::new(Cell::new(0)),
                }),
            ),
            messages: Logs::default(),
            config: BattleConfig::from_store("", &BattleConfigFile::decode("{}").unwrap()),
        }
    }

    fn items(&self) -> QuestItems {
        let run = SupportedRun::check(&self.config, &self.prefs).unwrap();
        QuestItems::new(run.into_parts().quest_items, QuestTuning::default())
    }

    fn fgo<'a>(&'a self, api: &'a Fixture) -> FgoAutomataApi<'a, Fixture> {
        FgoAutomataApi::new(
            api,
            &self.prefs,
            &self.images,
            &self.locations,
            &self.messages,
        )
    }

    fn fixture(&self, dialog_mode: bool, kind: Kind) -> Fixture {
        Fixture::new(dialog_mode, kind, &self.locations)
    }

    fn launch(&self, api: &Fixture) -> ScriptResult<()> {
        let items = self.items();
        QuestLaunch::new(PartySelection::new(-1), items, QuestTuning::default().quest)
            .start(&self.fgo(api))
    }

    fn prepare(&self, api: &Fixture) -> ScriptResult<()> {
        self.items().prepare(&self.fgo(api))
    }
}

fn kr_world() -> World {
    World::new(GameServer::Kr, false)
}

fn jp_world() -> World {
    World::new(GameServer::Jp(Jp::Original), false)
}

fn trace(f: &Fixture) -> Vec<&'static str> {
    f.trace
        .borrow()
        .iter()
        .map(|t| match t.as_str() {
            "main" => "main",
            "storm" => "storm",
            "tea" => "tea",
            "close" => "close",
            "quest" => "quest",
            other => panic!("{other}"),
        })
        .collect()
}

fn fails_before_quest(result: ScriptResult<()>, f: &Fixture) {
    assert_eq!(
        result,
        Err(ScriptError::BattleExit(ExitReason::QuestItemSettingFailed))
    );
    assert!(!trace(f).contains(&"quest"));
}

fn stops_unread(result: ScriptResult<()>, f: &Fixture) {
    assert_eq!(
        result,
        Err(ScriptError::BattleExit(ExitReason::QuestItemStateUnknown))
    );
    assert!(!trace(f).contains(&"quest"));
}

#[test]
fn custom_polling_still_stops_after_ten_unsuccessful_reads() {
    let w = jp_world();
    let f = w.fixture(true, Kind::Teapot);
    f.state.borrow_mut().hide_state = true;
    let tuning = QuestTuning::new(100, 0, 100, 1000);
    let run = SupportedRun::check(&w.config, &w.prefs).unwrap();
    let result = QuestItems::new(run.into_parts().quest_items, tuning).prepare(&w.fgo(&f));
    assert_eq!(
        f.waits.borrow().as_slice(),
        vec![(Duration::from_secs(1), true); 10].as_slice()
    );
    assert!(trace(&f).is_empty());
    stops_unread(result, &f);
}

#[test]
fn all_four_requested_combinations_are_applied_independently_before_closing_and_starting() {
    for w in [kr_world(), jp_world()] {
        for initial_storm in [false, true] {
            for initial_tea in [false, true] {
                let (want_storm, want_tea) = (false, false);
                let f = w.fixture(true, Kind::Teapot);
                {
                    let mut s = f.state.borrow_mut();
                    s.storm = initial_storm;
                    s.tea = initial_tea;
                }
                w.launch(&f).unwrap();
                assert_eq!(f.state.borrow().storm, want_storm);
                assert_eq!(f.state.borrow().tea, want_tea);
                let mut expected = vec!["main"];
                if initial_storm != want_storm {
                    expected.push("storm");
                }
                if initial_tea != want_tea {
                    expected.push("tea");
                }
                expected.extend(["close", "quest"]);
                assert_eq!(trace(&f), expected);
            }
        }
    }
}

#[test]
fn direct_controls_verify_the_probe_flip_and_restore_only_when_needed_for_either_item() {
    let w = jp_world();
    for kind in [Kind::StormPod, Kind::Teapot] {
        for initial in [false, true] {
            let wanted = false;
            let f = w.fixture(false, kind);
            {
                let mut s = f.state.borrow_mut();
                s.storm = initial;
                s.tea = initial;
            }
            w.launch(&f).unwrap();
            let s = f.state.borrow();
            assert_eq!(
                if kind == Kind::StormPod {
                    s.storm
                } else {
                    s.tea
                },
                wanted
            );
            assert_eq!(
                trace(&f),
                if initial == wanted {
                    vec!["main", "main", "quest"]
                } else {
                    vec!["main", "quest"]
                }
            );
        }
    }
}

#[test]
fn delayed_direct_change_is_confirmed_before_deciding_whether_to_restore() {
    let w = jp_world();
    let f = w.fixture(false, Kind::Teapot);
    f.state.borrow_mut().settle_frames = 3;
    w.launch(&f).unwrap();
    assert_eq!(trace(&f), vec!["main", "main", "quest"]);
}

#[test]
fn bypass_and_unsupported_servers_perform_no_item_capture_or_template_load() {
    for bypass in [false, true] {
        let w = if bypass {
            World::new(GameServer::Jp(Jp::Original), true)
        } else {
            World::new(GameServer::En(En::Original), false)
        };
        let f = w.fixture(true, Kind::Teapot);
        w.prepare(&f).unwrap();
        assert!(trace(&f).is_empty());
        assert_eq!(f.snapshots.get(), 0);
        assert!(w.images.requested.borrow().is_empty());
    }
}

#[test]
fn quest_with_no_item_control_starts_without_an_item_click() {
    let w = jp_world();
    let f = w.fixture(true, Kind::Teapot);
    f.state.borrow_mut().absent = true;
    w.launch(&f).unwrap();
    assert_eq!(trace(&f), vec!["quest"]);
}

#[test]
fn initial_unreadable_or_ambiguous_controls_stop_before_the_quest_without_item_clicks() {
    let w = jp_world();
    for failure in 0..=3 {
        let f = w.fixture(true, Kind::Teapot);
        {
            let mut s = f.state.borrow_mut();
            s.hide_state = failure == 0;
            s.ambiguous_state = failure == 1;
            s.ambiguous_icon = failure == 2;
            s.hide_icon = failure == 3;
        }
        let result = w.launch(&f);
        assert!(trace(&f).is_empty(), "{failure}");
        stops_unread(result, &f);
    }
}

#[test]
fn failed_direct_restoration_cannot_start_with_the_probe_state() {
    let w = jp_world();
    let f = w.fixture(false, Kind::Teapot);
    f.state.borrow_mut().ignore_restore = true;
    fails_before_quest(w.launch(&f), &f);
    assert_eq!(trace(&f), vec!["main", "main"]);
}

#[test]
fn non_party_frame_without_item_evidence_is_unavailable_and_never_tapped() {
    let w = jp_world();
    let f = w.fixture(true, Kind::Teapot);
    f.state.borrow_mut().absent = true;
    assert_eq!(w.items().reader().read(&w.fgo(&f)), Ok(View::Unavailable));
    w.prepare(&f).unwrap();
    assert!(trace(&f).is_empty());
}

#[test]
fn a_main_control_which_does_not_respond_stops_after_one_probe() {
    let w = jp_world();
    for dialog in [false, true] {
        let f = w.fixture(dialog, Kind::Teapot);
        f.state.borrow_mut().ignore_taps = true;
        fails_before_quest(w.launch(&f), &f);
        assert_eq!(trace(&f), vec!["main"]);
    }
}

#[test]
fn failed_dialog_close_prevents_quest_start() {
    let w = jp_world();
    let f = w.fixture(true, Kind::Teapot);
    f.state.borrow_mut().ignore_close = true;
    fails_before_quest(w.launch(&f), &f);
    assert_eq!(trace(&f), vec!["main", "close"]);
}

#[test]
fn partial_dialog_and_changed_state_after_closing_both_stop_before_starting() {
    let w = jp_world();
    let partial = w.fixture(true, Kind::Teapot);
    {
        let mut s = partial.state.borrow_mut();
        s.modal = true;
        s.partial_dialog = true;
    }
    let result = w.prepare(&partial);
    assert!(trace(&partial).is_empty());
    stops_unread(result, &partial);
    let wrong = w.fixture(true, Kind::Teapot);
    wrong.state.borrow_mut().wrong_after_close = true;
    fails_before_quest(w.launch(&wrong), &wrong);
    assert_eq!(trace(&wrong), vec!["main", "close"]);
}

#[test]
fn quest_launch_needs_no_bond_party_capture_after_item_settings_are_settled() {
    let w = jp_world();
    let f = w.fixture(true, Kind::Teapot);
    w.launch(&f).unwrap();
    assert_eq!(trace(&f), vec!["main", "close", "quest"]);
}

#[test]
fn kr_native_modal_heading_works_without_loosening_control_confirmation() {
    let kr = kr_world();
    let f = kr.fixture(true, Kind::Teapot);
    f.state.borrow_mut().native_heading_only = true;
    kr.launch(&f).unwrap();
    assert_eq!(trace(&f), vec!["main", "close", "quest"]);
    let partial = kr.fixture(true, Kind::Teapot);
    {
        let mut s = partial.state.borrow_mut();
        s.native_heading_only = true;
        s.modal = true;
        s.partial_dialog = true;
    }
    let result = kr.prepare(&partial);
    assert!(trace(&partial).is_empty());
    stops_unread(result, &partial);
    let jp = jp_world();
    let f = jp.fixture(true, Kind::Teapot);
    {
        let mut s = f.state.borrow_mut();
        s.native_heading_only = true;
        s.modal = true;
    }
    let result = jp.prepare(&f);
    assert!(trace(&f).is_empty());
    stops_unread(result, &f);
    assert!(
        !jp.images
            .requested
            .borrow()
            .contains(&Images::QuestItemDialogKrNative)
    );
}

#[test]
fn launch_uses_one_second_either_side_of_items_and_two_seconds_after_start_on_every_server() {
    for server in [
        GameServer::Kr,
        GameServer::Jp(Jp::Original),
        GameServer::En(En::Original),
        GameServer::Cn,
        GameServer::Tw,
    ] {
        let w = World::new(server, false);
        let f = w.fixture(true, Kind::Teapot);
        w.launch(&f).unwrap();
        let long: Vec<(Duration, bool)> = f
            .waits
            .borrow()
            .iter()
            .copied()
            .filter(|(d, _)| *d >= Duration::from_secs(1))
            .collect();
        assert_eq!(
            long,
            vec![
                (Duration::from_secs(1), true),
                (Duration::from_secs(1), true),
                (Duration::from_secs(2), true)
            ],
            "{server}"
        );
        let item_trace: Vec<&str> = if matches!(server, GameServer::Kr | GameServer::Jp(_)) {
            vec!["main", "close"]
        } else {
            Vec::new()
        };
        let mut expected = item_trace;
        expected.push("quest");
        assert_eq!(trace(&f), expected, "{server}");
    }
}

#[test]
fn using_teapots_or_storm_pods_is_refused_only_where_quest_items_act() {
    use scripts::entrypoints::auto_battle::UnsupportedSetting;
    for (server, ignore, acts) in [
        (GameServer::Kr, false, true),
        (GameServer::Jp(Jp::Original), false, true),
        (GameServer::Jp(Jp::BetterFgo), false, true),
        (GameServer::Kr, true, false),
        (GameServer::En(En::Original), false, false),
        (GameServer::Cn, false, false),
        (GameServer::Tw, false, false),
    ] {
        for (tea, storm) in [(true, false), (false, true), (true, true)] {
            let mut core = PrefsCore::from_store(&PrefStore::new());
            core.ignore_quest_item_usage = ignore;
            let prefs = Preferences::new(
                core,
                server,
                PerServerConfigPrefs {
                    use_teapot: tea,
                    use_storm_pod: storm,
                    ..PerServerConfigPrefs::default()
                },
            );
            let config = BattleConfig::from_store("", &BattleConfigFile::decode("{}").unwrap());
            let result =
                SupportedRun::check(&config, &prefs).map(|run| run.quest_items().keeps_items_off());
            if acts {
                assert_eq!(
                    result,
                    Err(ExitReason::UnsupportedSetting(
                        UnsupportedSetting::QuestItemUse
                    )),
                    "{server} {ignore} {tea} {storm}"
                );
            } else {
                assert_eq!(result, Ok(false), "{server} {ignore} {tea} {storm}");
            }
        }
        let prefs = {
            let mut core = PrefsCore::from_store(&PrefStore::new());
            core.ignore_quest_item_usage = ignore;
            Preferences::new(core, server, PerServerConfigPrefs::default())
        };
        let config = BattleConfig::from_store("", &BattleConfigFile::decode("{}").unwrap());
        assert_eq!(
            SupportedRun::check(&config, &prefs).map(|run| run.quest_items().keeps_items_off()),
            Ok(acts)
        );
    }
}

#[test]
fn custom_item_milliseconds_and_feature_multiplier_reach_taps_polls_launch_and_matches_turning_items_off()
 {
    let w = jp_world();
    let f = w.fixture(true, Kind::Teapot);
    {
        let mut s = f.state.borrow_mut();
        s.storm = true;
        s.tea = true;
    }
    let tuning = QuestTuning::new(200, 3, 250, 700);
    let plan = SupportedRun::check(&w.config, &w.prefs)
        .unwrap()
        .into_parts()
        .quest_items;
    QuestLaunch::new(
        PartySelection::new(-1),
        QuestItems::new(plan, tuning),
        tuning.quest,
    )
    .start(&w.fgo(&f))
    .unwrap();
    let waits = f.waits.borrow();
    let count = |d: Duration, scaled: bool| waits.iter().filter(|w| **w == (d, scaled)).count();
    assert_eq!(count(Duration::from_millis(500), false), 4);
    assert!(count(Duration::from_millis(1400), true) >= 4);
    assert_eq!(count(Duration::from_secs(2), true), 2);
    assert_eq!(count(Duration::from_secs(4), true), 1);
    let matches = f.matches.borrow();
    assert!(matches.contains(&("exists", f.heading, Some(0.9 + 0.03))));
    assert!(matches.contains(&("exists", f.main, Some(0.88 + 0.03))));
    assert!(
        matches
            .iter()
            .any(|(kind, _, similarity)| *kind == "findAll" && *similarity == Some(0.88 + 0.03))
    );
    assert_eq!(trace(&f), vec!["main", "storm", "tea", "close", "quest"]);
}
