#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::cell::{Cell, RefCell};
use std::time::Duration;

use automata::{
    AutomataApi, AutomataError, AutomataResult, Clock, Location, Match, Region,
    ScriptAbortException, Sleep, VisionPattern,
};
use scripts::modules::mission_popup_clear::MissionPopupClear;

#[derive(Default)]
struct TestClock(Cell<Duration>);

impl TestClock {
    fn advance(&self, by: Duration) {
        self.0.set(self.0.get() + by);
    }
}

impl Clock for TestClock {
    fn now(&self) -> Duration {
        self.0.get()
    }

    fn sleep(&self, _duration: Duration) -> AutomataResult<Sleep> {
        Err(AutomataError::Unsupported("sleep"))
    }
}

struct ClickApi<'c> {
    clicks: RefCell<Vec<(Location, i32)>>,
    other_calls: Cell<u32>,
    on_click: Box<dyn Fn(usize) -> AutomataResult<()> + 'c>,
}

impl<'c> ClickApi<'c> {
    fn new(on_click: impl Fn(usize) -> AutomataResult<()> + 'c) -> Self {
        ClickApi {
            clicks: RefCell::new(Vec::new()),
            other_calls: Cell::new(0),
            on_click: Box::new(on_click),
        }
    }

    fn other(&self) -> AutomataError {
        self.other_calls.set(self.other_calls.get() + 1);
        AutomataError::Unsupported("not a click")
    }
}

impl AutomataApi for ClickApi<'_> {
    type Pattern = VisionPattern;

    fn get_pattern(&self, _region: Region, _tag: &str) -> AutomataResult<VisionPattern> {
        Err(self.other())
    }
    fn use_same_snap_in<T, E: From<AutomataError>>(
        &self,
        _block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        Err(self.other().into())
    }
    fn use_color<T, E: From<AutomataError>>(
        &self,
        _block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        Err(self.other().into())
    }
    fn wait(&self, _duration: Duration, _apply_multiplier: bool) -> AutomataResult<()> {
        Err(self.other())
    }
    fn click(&self, location: Location, times: i32) -> AutomataResult<()> {
        self.clicks.borrow_mut().push((location, times));
        (self.on_click)(self.clicks.borrow().len())
    }
    fn exists(
        &self,
        _region: Region,
        _image: &VisionPattern,
        _timeout: Duration,
        _similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        Err(self.other())
    }
    fn wait_vanish(
        &self,
        _region: Region,
        _image: &VisionPattern,
        _timeout: Duration,
        _similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        Err(self.other())
    }
    fn find_all(
        &self,
        _region: Region,
        _pattern: &VisionPattern,
        _similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>> {
        Err(self.other())
    }
    fn is_white(&self, _region: Region) -> AutomataResult<bool> {
        Err(self.other())
    }
    fn is_black(&self, _region: Region) -> AutomataResult<bool> {
        Err(self.other())
    }
    fn detect_text(&self, _region: Region, _outlined_text: bool) -> AutomataResult<String> {
        Err(self.other())
    }
    fn exists_map(
        &self,
        _items: &[(&VisionPattern, Region)],
        _timeout: Duration,
        _similarity: Option<f64>,
        _require_all: bool,
    ) -> AutomataResult<bool> {
        Err(self.other())
    }
}

const TARGET: Location = Location { x: 1280, y: 100 };

#[test]
fn taps_batches_of_10_until_duration_has_passed_and_never_captures() {
    let clock = TestClock::default();
    let api = ClickApi::new(|_| {
        clock.advance(Duration::from_millis(800));
        Ok(())
    });

    MissionPopupClear::new(TARGET)
        .clear(&api, &clock, Duration::from_secs(10))
        .unwrap();

    assert_eq!(api.clicks.borrow().len(), 13);
    assert!(api.clicks.borrow().iter().all(|c| *c == (TARGET, 10)));
    assert_eq!(api.other_calls.get(), 0);
}

#[test]
fn always_taps_at_least_one_batch_even_when_first_batch_has_zero_or_large_elapsed_step() {
    let clock_zero_then_large = TestClock::default();
    let api = ClickApi::new(|batches| {
        if batches > 1 {
            clock_zero_then_large.advance(Duration::from_secs(15));
        }
        Ok(())
    });
    MissionPopupClear::new(TARGET)
        .clear(&api, &clock_zero_then_large, Duration::from_secs(10))
        .unwrap();
    assert_eq!(api.clicks.borrow().len(), 2);

    let clock_zero_duration = TestClock::default();
    let zero_duration_api = ClickApi::new(|_| Ok(()));
    MissionPopupClear::new(TARGET)
        .clear(&zero_duration_api, &clock_zero_duration, Duration::ZERO)
        .unwrap();
    assert_eq!(zero_duration_api.clicks.borrow().len(), 1);
}

#[test]
fn stop_request_during_clicking_stops_immediately_and_propagates() {
    let clock = TestClock::default();
    let api = ClickApi::new(|batches| {
        clock.advance(Duration::from_millis(800));
        if batches == 3 {
            return Err(ScriptAbortException.into());
        }
        Ok(())
    });

    let error = MissionPopupClear::new(TARGET)
        .clear(&api, &clock, Duration::from_secs(10))
        .unwrap_err();
    assert!(error.is_script_abort(), "{error}");
    assert_eq!(api.clicks.borrow().len(), 3);
}

#[test]
fn clamp_seconds_keeps_values_within_1_to_60() {
    assert_eq!(MissionPopupClear::clamp_seconds(-5), 1);
    assert_eq!(MissionPopupClear::clamp_seconds(0), 1);
    assert_eq!(MissionPopupClear::clamp_seconds(1), 1);
    assert_eq!(MissionPopupClear::clamp_seconds(10), 10);
    assert_eq!(MissionPopupClear::clamp_seconds(60), 60);
    assert_eq!(MissionPopupClear::clamp_seconds(61), 60);
    assert_eq!(MissionPopupClear::clamp_seconds(999), 60);
}
