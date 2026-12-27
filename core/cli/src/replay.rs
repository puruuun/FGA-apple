use crate::port::{Gesture, Port};
use crate::recording::{Event, Kind, Recording, read_frame};
use automata::{AutomataError, AutomataResult, Clock, ScriptControl, Sleep};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Copy)]
struct Capture {
    line: usize,
    shot: u64,
    frame: u64,
}

pub struct Replay {
    recording: Recording,
    next: Cell<usize>,
    matched: Cell<usize>,
    now: Cell<Duration>,
    idle_checks: Cell<u32>,
    decoded_frames: RefCell<HashSet<u64>>,
    last_capture: Cell<Option<Capture>>,
    last_message: Cell<Option<&'static str>>,
    failure: OnceCell<String>,
}

impl Replay {
    pub fn new(mut recording: Recording) -> Result<Self, String> {
        if !recording.complete() {
            return Err("incomplete recording: missing exit".into());
        }
        // Event lines are completion ordered. Overlapping calls can have reversed start times.
        let mut pending_gesture = u64::MAX;
        for event in recording.events.iter_mut().rev() {
            match &mut event.kind {
                Kind::Gesture(_) => pending_gesture = event.t,
                Kind::Screenshot { frame_until } => *frame_until = event.t.min(pending_gesture),
                _ => {}
            }
        }
        if !recording
            .events
            .iter()
            .any(|e| matches!(e.kind, Kind::Screenshot { .. }))
        {
            return Err("recording has no screenshot events".into());
        }
        Ok(Self {
            recording,
            next: Cell::new(0),
            matched: Cell::new(0),
            now: Cell::new(Duration::ZERO),
            idle_checks: Cell::new(0),
            decoded_frames: RefCell::default(),
            last_capture: Cell::new(None),
            last_message: Cell::new(None),
            failure: OnceCell::new(),
        })
    }

    fn fail(&self, message: String) -> String {
        self.failure.get_or_init(|| message).clone()
    }

    fn check(&self) -> Result<(), String> {
        if let Some(message) = self.failure.get() {
            return Err(message.clone());
        }
        // Bound loops that only poll cancellation or wait without advancing the event stream.
        if self.idle_checks.get() >= 4096 {
            return Err(self.fail("replay stalled without consuming an event".into()));
        }
        self.idle_checks.set(self.idle_checks.get() + 1);
        Ok(())
    }

    fn current(&self) -> Result<&Event, String> {
        self.check()?;
        let event = self
            .recording
            .events
            .get(self.next.get())
            .ok_or_else(|| self.fail("replay exhausted".into()))?;
        if matches!(event.kind, Kind::PerformedPinch) {
            return Err(self.fail(format!(
                "line {}: recorded performed pinch is unsupported",
                event.line
            )));
        }
        Ok(event)
    }

    fn advance(&self, event: &Event) {
        self.next.set(self.next.get() + 1);
        self.now
            .set(self.now.get().max(Duration::from_millis(event.t)));
        self.idle_checks.set(0);
    }

    // Polling frequency can differ, but no screenshot request may cross a pending action.
    fn next_action(&self) -> Result<&Event, String> {
        loop {
            let event = self.current()?;
            if !matches!(event.kind, Kind::Screenshot { .. }) {
                return Ok(event);
            }
            self.advance(event);
        }
    }

    fn difference(&self, event: &Event, actual: &str) -> String {
        let expected = match &event.kind {
            Kind::Screenshot { .. } => "screenshot".into(),
            Kind::Gesture(gesture) => format!("{gesture:?}"),
            Kind::PerformedPinch => "pinch".into(),
            Kind::Exit { reason, runs } => exit_label(reason, *runs),
        };
        let capture = self
            .last_capture
            .get()
            .map(|c| format!(", last screenshot={}ms frame={}ms", c.shot, c.frame))
            .unwrap_or_default();
        let context = self
            .last_message
            .get()
            .map(|name| format!(", last message={name}"))
            .unwrap_or_default();
        self.fail(format!(
            "line {} (t={}ms{capture}{context}): expected {expected}, actual {actual}",
            event.line, event.t
        ))
    }

    fn frame_at(&self, event: &Event, until: u64) -> Result<(u64, &Path), String> {
        self.recording.frame_at(until).ok_or_else(|| {
            self.fail(format!(
                "line {}: no frame at or before screenshot t={}ms",
                event.line, event.t
            ))
        })
    }

    fn read_jpeg(&self, event: &Event, time: u64, path: &Path) -> Result<Vec<u8>, String> {
        read_frame(path).map_err(|_| {
            self.fail(format!(
                "line {}: cannot read frame at {time}ms",
                event.line
            ))
        })
    }

    // Only a matching run needs the frames skipped due to different polling rates.
    fn validate_skipped_frames(&self) -> Result<(), String> {
        let mut decoded = self.decoded_frames.borrow_mut();
        for event in &self.recording.events {
            let Kind::Screenshot { frame_until } = event.kind else {
                continue;
            };
            let (time, path) = self.frame_at(event, frame_until)?;
            if decoded.contains(&time) {
                continue;
            }
            let bytes = self.read_jpeg(event, time, path)?;
            crate::images::validate_jpeg(&bytes, self.recording.screen).map_err(|_| {
                self.fail(format!("line {}: invalid JPEG frame={time}ms", event.line))
            })?;
            decoded.insert(time);
        }
        Ok(())
    }

    pub fn finish(&self, reason: &str, runs: i32) -> Result<usize, String> {
        let event = self.next_action()?;
        if let Kind::Exit {
            reason: expected,
            runs: count,
        } = &event.kind
            && expected == reason
            && *count == runs
            && comparable_exit(reason)
        {
            if self.last_capture.get().is_none() {
                return Err(self.difference(
                    event,
                    &format!("{} (no screenshot consumed)", exit_label(reason, runs)),
                ));
            }
            self.validate_skipped_frames()?;
            return Ok(self.matched.get());
        }
        Err(self.difference(event, &exit_label(reason, runs)))
    }
}

// Compare Kotlin AutoBattle.ExitReason outcomes, excluding setup errors, aborts
// and Rust-only safety stops. The v1 host records the class name, not card data.
fn comparable_exit(reason: &str) -> bool {
    matches!(
        reason,
        "CEGet"
            | "FirstClearRewards"
            | "InventoryFull"
            | "DirectCardsUnavailable"
            | "LimitRuns"
            | "StopAfterThisRun"
            | "OutOfCommandSpells"
            | "ShuffleUntilReturnFailed"
            | "ShuffleUntilUnmet"
            | "TurnLimitRetreatStreak"
            | "SupportSelectionManual"
            | "SupportSelectionPreferredNotSet"
            | "APRanOut"
            | "WithdrawDisabled"
            | "LimitCEs"
    )
}

fn exit_label(reason: &str, runs: i32) -> String {
    let name = if comparable_exit(reason) {
        reason
    } else {
        "<unrecognized or failed exit>"
    };
    format!("exit {name} runs={runs}")
}

impl Clock for Replay {
    fn now(&self) -> Duration {
        self.now.get()
    }

    fn sleep(&self, duration: Duration) -> AutomataResult<Sleep> {
        self.check().map_err(AutomataError::Platform)?;
        self.now.set(self.now.get().saturating_add(duration));
        Ok(Sleep::Elapsed)
    }
}

impl ScriptControl for Replay {
    fn is_exit_requested(&self) -> bool {
        self.check().is_err()
    }
    fn is_paused(&self) -> bool {
        false
    }
    fn wait_while_paused(&self) -> AutomataResult<()> {
        self.check().map_err(AutomataError::Platform)
    }
}

impl Port for Replay {
    fn message(&self, name: &'static str) {
        self.last_message.set(Some(name));
    }

    fn screenshot_jpeg(&self) -> AutomataResult<Vec<u8>> {
        let event = self.current().map_err(AutomataError::Platform)?;
        let Kind::Screenshot { frame_until } = event.kind else {
            return Err(AutomataError::Platform(
                self.difference(event, "screenshot (capture schedule exhausted)"),
            ));
        };
        let (time, path) = self
            .frame_at(event, frame_until)
            .map_err(AutomataError::Platform)?;
        let bytes = self
            .read_jpeg(event, time, path)
            .map_err(AutomataError::Platform)?;
        // Platform::take_screenshot decodes every returned JPEG before the run can succeed.
        self.decoded_frames.borrow_mut().insert(time);
        self.last_capture.set(Some(Capture {
            line: event.line,
            shot: event.t,
            frame: time,
        }));
        self.advance(event);
        Ok(bytes)
    }

    fn frame_error(&self, _: AutomataError) -> AutomataError {
        let message = match self.last_capture.get() {
            Some(c) => format!(
                "line {} (t={}ms): invalid JPEG or dimensions at frame={}ms",
                c.line, c.shot, c.frame
            ),
            None => "invalid JPEG frame".to_owned(),
        };
        AutomataError::Platform(self.fail(message))
    }

    fn gesture(&self, gesture: Gesture) -> AutomataResult<()> {
        let event = self.next_action().map_err(AutomataError::Platform)?;
        if !matches!(event.kind, Kind::Gesture(expected) if expected == gesture) {
            return Err(AutomataError::Platform(
                self.difference(event, &format!("{gesture:?}")),
            ));
        }
        self.advance(event);
        self.matched.set(self.matched.get() + 1);
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::recording::tests::{EXIT, Fixture, SHOT, TAP};
    const TAP_ACTION: Gesture = Gesture::Tap {
        x: 123,
        y: 456,
        times: 2,
    };
    const SWIPE: &str = "{\"t\":15,\"type\":\"swipe\",\"x1\":1,\"y1\":2,\"x2\":3,\"y2\":4}\n";
    const PINCH: &str = "{\"t\":2,\"type\":\"pinch\",\"ax1\":1,\"ay1\":2,\"ax2\":3,\"ay2\":4,\"bx1\":5,\"by1\":6,\"bx2\":7,\"by2\":8,\"durationMs\":100,\"performed\":false}\n";

    #[test]
    fn frame_floor_and_event_order_do_not_follow_elapsed_sleep_or_sorted_events() {
        let dir = Fixture::new(&format!(
            "{SHOT}{TAP}{SWIPE}{}{}{}",
            SWIPE.replace("swipe", "scroll"),
            SHOT.replace("10", "100000001"),
            EXIT.replace("38", "100000001")
        ));
        dir.write("frames/00000010.jpg", "exact");
        dir.write("frames/11.jpg", "future");
        dir.write("frames/99999999.jpg", "older");
        dir.write("frames/100000000.jpg", "latest");
        let r = Replay::new(dir.open().unwrap()).unwrap();
        assert_eq!(r.screenshot_jpeg().unwrap(), b"exact");
        assert_eq!(r.now(), Duration::from_millis(10));
        assert_eq!(r.sleep(Duration::from_secs(1)).unwrap(), Sleep::Elapsed);
        r.gesture(TAP_ACTION).unwrap();
        r.gesture(Gesture::Swipe {
            x1: 1,
            y1: 2,
            x2: 3,
            y2: 4,
        })
        .unwrap();
        r.gesture(Gesture::Scroll {
            x1: 1,
            y1: 2,
            x2: 3,
            y2: 4,
        })
        .unwrap();
        assert_eq!(r.now(), Duration::from_millis(1010));
        assert_eq!(r.screenshot_jpeg().unwrap(), b"latest");
        assert_eq!(r.finish("LimitRuns", 1), Ok(3));
    }

    #[test]
    fn first_difference_is_sticky_even_after_more_calls() {
        let dir = Fixture::new(&format!(
            "{SHOT}{{\"t\":3,\"type\":\"log\",\"text\":\"private\"}}\n{TAP}{EXIT}"
        ));
        for wrong in [
            Gesture::Tap {
                x: 122,
                y: 456,
                times: 2,
            },
            Gesture::Tap {
                x: 123,
                y: 456,
                times: 1,
            },
            Gesture::Scroll {
                x1: 1,
                y1: 2,
                x2: 3,
                y2: 4,
            },
        ] {
            let r = Replay::new(dir.open().unwrap()).unwrap();
            r.screenshot_jpeg().unwrap();
            assert!(r.gesture(wrong).is_err());
            assert!(r.is_exit_requested());
            assert!(r.gesture(TAP_ACTION).is_err());
            let msg = r.finish("Abort", 0).unwrap_err();
            assert!(
                msg.contains("line 3")
                    && msg.contains("expected")
                    && msg.contains("actual")
                    && msg.contains(&format!("{wrong:?}"))
                    && !msg.contains("private"),
                "{msg}"
            );
        }
    }

    #[test]
    fn no_frame_after_pending_action_or_exit_and_no_extra_action() {
        let dir = Fixture::new(&format!("{SHOT}{TAP}{SHOT}{EXIT}"));
        let r = Replay::new(dir.open().unwrap()).unwrap();
        r.screenshot_jpeg().unwrap();
        assert!(r.screenshot_jpeg().is_err());
        assert!(r.finish("LimitRuns", 1).unwrap_err().contains("line 2"));
        let r = Replay::new(dir.open().unwrap()).unwrap();
        r.screenshot_jpeg().unwrap();
        assert!(r.finish("LimitRuns", 1).unwrap_err().contains("line 2"));
        let r = Replay::new(dir.open().unwrap()).unwrap();
        r.gesture(TAP_ACTION).unwrap();
        r.screenshot_jpeg().unwrap();
        assert!(r.gesture(TAP_ACTION).is_err());
        assert!(r.finish("LimitRuns", 1).unwrap_err().contains("line 4"));
        let r = Replay::new(dir.open().unwrap()).unwrap();
        r.gesture(TAP_ACTION).unwrap();
        r.screenshot_jpeg().unwrap();
        assert!(r.screenshot_jpeg().is_err());
    }

    #[test]
    fn exit_reason_and_count_are_exact_and_diagnostics_are_redacted() {
        let dir = Fixture::new(&format!("{SHOT}{EXIT}"));
        for (reason, count) in [("LimitRuns", 0), ("APRanOut", 1), ("private", 1)] {
            let r = Replay::new(dir.open().unwrap()).unwrap();
            r.screenshot_jpeg().unwrap();
            let error = r.finish(reason, count).unwrap_err();
            assert!(error.contains("line 2") && !error.contains("private"));
        }
        dir.write(
            "events.jsonl",
            &format!(
                "{SHOT}{}",
                EXIT.replace("LimitRuns", "Unexpected / private")
            ),
        );
        let r = Replay::new(dir.open().unwrap()).unwrap();
        r.screenshot_jpeg().unwrap();
        assert!(
            !r.finish("Unexpected / private", 1)
                .unwrap_err()
                .contains("private")
        );
    }

    #[test]
    fn unperformed_pinch_is_informational_but_performed_pinch_partial_and_missing_frames_fail() {
        let dir = Fixture::new(&format!("{SHOT}{PINCH}{EXIT}"));
        let r = Replay::new(dir.open().unwrap()).unwrap();
        r.screenshot_jpeg().unwrap();
        assert_eq!(r.finish("LimitRuns", 1), Ok(0));
        dir.write(
            "events.jsonl",
            &format!("{SHOT}{}{EXIT}", PINCH.replace("false", "true")),
        );
        let r = Replay::new(dir.open().unwrap()).unwrap();
        r.screenshot_jpeg().unwrap();
        assert!(
            r.finish("LimitRuns", 1)
                .unwrap_err()
                .contains("line 2: recorded performed pinch")
        );
        dir.write(
            "events.jsonl",
            &format!("{}{EXIT}", SHOT.replace("10", "8")),
        );
        let r = Replay::new(dir.open().unwrap()).unwrap();
        assert!(r.screenshot_jpeg().is_err());
        assert!(
            r.finish("LimitRuns", 1)
                .unwrap_err()
                .contains("line 1: no frame")
        );
        for events in [SHOT.to_string(), EXIT.to_string()] {
            dir.write("events.jsonl", &events);
            assert!(Replay::new(dir.open().unwrap()).is_err());
        }
    }

    #[test]
    fn missing_skipped_frame_blocks_an_otherwise_matching_exit() {
        let dir = Fixture::new(&format!("{SHOT}{}{EXIT}", SHOT.replace("10", "8")));
        let r = Replay::new(dir.open().unwrap()).unwrap();
        r.screenshot_jpeg().unwrap();
        assert!(
            r.finish("LimitRuns", 1)
                .unwrap_err()
                .contains("line 2: no frame")
        );
    }

    #[test]
    fn deletion_between_inspection_and_lazy_read_and_stalled_clock_fail_closed() {
        let dir = Fixture::new(&format!("{SHOT}{EXIT}"));
        let r = Replay::new(dir.open().unwrap()).unwrap();
        let stalled = Replay::new(dir.open().unwrap()).unwrap();
        std::fs::remove_file(dir.0.join("frames/00000009.jpg")).unwrap();
        assert!(r.screenshot_jpeg().is_err());
        assert!(r.finish("LimitRuns", 1).is_err());
        assert!((0..10000).any(|_| stalled.sleep(Duration::ZERO).is_err()));
        assert!(stalled.finish("LimitRuns", 1).is_err());
    }

    #[test]
    fn overlapping_capture_cannot_reveal_post_gesture_frames() {
        let dir = Fixture::new(&format!("{}{TAP}{EXIT}", SHOT.replace("10", "30")));
        dir.write("frames/20.jpg", "at tap");
        dir.write("frames/21.jpg", "after tap");
        let r = Replay::new(dir.open().unwrap()).unwrap();
        assert_eq!(r.screenshot_jpeg().unwrap(), b"at tap");
    }

    #[test]
    fn missing_initial_capture_cannot_prove_a_match() {
        let dir = Fixture::new(&format!("{SHOT}{EXIT}"));
        let r = Replay::new(dir.open().unwrap()).unwrap();
        assert!(
            r.finish("LimitRuns", 1)
                .unwrap_err()
                .contains("no screenshot consumed")
        );
    }

    #[test]
    fn a_rust_only_pod_safety_stop_cannot_match_a_kotlin_recording() {
        let dir = Fixture::new(&format!(
            "{SHOT}{}",
            EXIT.replace("LimitRuns", "PodUseConfirmation")
        ));
        let r = Replay::new(dir.open().unwrap()).unwrap();
        r.screenshot_jpeg().unwrap();
        assert!(r.finish("PodUseConfirmation", 1).is_err());
    }

    #[test]
    fn an_internal_setup_failure_cannot_be_a_successful_exit() {
        let dir = Fixture::new(&format!(
            "{SHOT}{}",
            EXIT.replace("LimitRuns", "SupportNotFromRun")
        ));
        let r = Replay::new(dir.open().unwrap()).unwrap();
        r.screenshot_jpeg().unwrap();
        assert!(r.finish("SupportNotFromRun", 1).is_err());
    }
}
