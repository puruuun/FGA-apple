#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/clock.rs"]
mod clock;
#[path = "common/fakes.rs"]
mod fakes;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use automata::Clock;
use scripts::enums::game_server_enum::GameServers;
use scripts::enums::support_class::SupportClass;
use scripts::modules::connection_retry::ConnectionRetry;
use scripts::modules::support_class_picker::SupportClassPicker;
use scripts::modules::support_screen::SupportScreen;
use scripts::modules::support_screen_refresher::SupportScreenRefresher;
use scripts::modules::support_selection_loop::SupportSelectionLoop;
use scripts::modules::unsupported_settings::SupportedConfig;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::prefs::support_preferences_common::SupportPreferencesCommon;
use scripts::script_error::ScriptResult;
use scripts::support_selection::support_selection_provider::SupportSelectionProvider;
use scripts::support_selection::support_selection_result::SupportSelectionResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Loading,
    ConnectionFailed,
    SomeSupports,
    NoSupports,
}

struct FakeSupportScreen {
    on_refresh: Box<dyn Fn(&FakeSupportScreen)>,
    state: Cell<State>,
    scroll_offset: Cell<i32>,
    selected_class: Cell<SupportClass>,
    refresh_count: Cell<i32>,
}

impl FakeSupportScreen {
    fn new() -> Self {
        FakeSupportScreen {
            on_refresh: Box::new(|s| s.state.set(State::Loading)),
            state: Cell::new(State::Loading),
            scroll_offset: Cell::new(0),
            selected_class: Cell::new(SupportClass::All),
            refresh_count: Cell::new(0),
        }
    }
}

impl SupportScreen for FakeSupportScreen {
    fn scroll_down(&self) -> ScriptResult<()> {
        self.scroll_offset.set(self.scroll_offset.get() + 1);
        Ok(())
    }

    fn scroll_to_top(&self) -> ScriptResult<()> {
        self.scroll_offset.set(0);
        Ok(())
    }

    fn click(&self, support_class: SupportClass) -> ScriptResult<()> {
        self.selected_class.set(support_class);
        Ok(())
    }

    fn delay(&self, _duration: Duration) -> ScriptResult<()> {
        Ok(())
    }

    fn refresh(&self) -> ScriptResult<()> {
        self.scroll_offset.set(0);
        self.refresh_count.set(self.refresh_count.get() + 1);
        (self.on_refresh)(self);
        Ok(())
    }

    fn refresh_available(&self) -> ScriptResult<bool> {
        Ok(true)
    }

    fn is_any_dialog_open(&self) -> ScriptResult<bool> {
        Ok(self.state.get() == State::ConnectionFailed)
    }

    fn no_supports_present(&self) -> ScriptResult<bool> {
        Ok(self.state.get() == State::NoSupports)
    }

    fn some_supports_present(&self) -> ScriptResult<bool> {
        Ok(self.state.get() == State::SomeSupports)
    }

    fn is_list_loaded(&self) -> ScriptResult<bool> {
        Ok(self.no_supports_present()? || self.some_supports_present()?)
    }
}

struct FakeSupportSelectionProvider<'f> {
    func: Box<dyn FnMut(i32) -> SupportSelectionResult + 'f>,
    index: i32,
}

impl SupportSelectionProvider for FakeSupportSelectionProvider<'_> {
    fn select(&mut self) -> ScriptResult<SupportSelectionResult> {
        let index = self.index;
        self.index += 1;
        Ok((self.func)(index))
    }
}

const COMMON_PREFS: SupportPreferencesCommon = SupportPreferencesCommon {
    max_updates: 3,
    mlb_similarity: 0.85,
    swipes_per_update: 5,
};

fn support_prefs(also_check_all: bool, support_class: SupportClass) -> BattleConfig {
    let json = format!(
        r#"{{"autoskill_support_class": "{support_class:?}", "also_check_all": {also_check_all}}}"#
    );
    BattleConfig::from_store("", &BattleConfigFile::decode(&json).unwrap())
}

fn test_support_selection(
    setup: impl FnOnce(&mut FakeSupportScreen),
    verify: impl FnOnce(&FakeSupportScreen),
    support_provider: impl Fn(&FakeSupportScreen) -> SupportSelectionResult,
) -> bool {
    let mut screen = FakeSupportScreen::new();
    setup(&mut screen);
    let config = support_prefs(false, SupportClass::None);
    let world = fakes::World::basic();
    let fgo = world.fgo();
    let clock: Rc<dyn Clock> = clock::clock();
    let found = {
        let screen_ref: &FakeSupportScreen = &screen;
        let class_picker = SupportClassPicker::new(
            screen_ref,
            SupportedConfig::check(&config, GameServers::DEFAULT).unwrap(),
        );
        let refresher = SupportScreenRefresher::new(
            &fgo,
            screen_ref,
            ConnectionRetry::new(),
            class_picker,
            clock,
        );
        let support_loop =
            SupportSelectionLoop::new(screen_ref, COMMON_PREFS, &refresher, class_picker);
        let mut provider = FakeSupportSelectionProvider {
            func: Box::new(|_| support_provider(screen_ref)),
            index: 0,
        };
        support_loop.select(&mut provider).unwrap()
    };
    verify(&screen);
    found
}

#[test]
fn support_not_found_after_refreshing_3_times() {
    assert!(!test_support_selection(
        |it| {
            it.state.set(State::NoSupports);
            it.on_refresh = Box::new(|s| s.state.set(State::NoSupports));
        },
        |it| assert_eq!(it.refresh_count.get(), 3),
        |_| SupportSelectionResult::Refresh,
    ));
}

#[test]
fn support_found_immediately() {
    assert!(test_support_selection(
        |it| it.state.set(State::SomeSupports),
        |it| {
            assert_eq!(it.scroll_offset.get(), 0);
            assert_eq!(it.refresh_count.get(), 0);
        },
        |_| SupportSelectionResult::Done,
    ));
}
