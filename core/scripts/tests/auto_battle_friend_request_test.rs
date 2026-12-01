#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

use harness::AutoBattleRun;
use scripts::entrypoints::auto_battle::ExitReason;
use scripts::enums::support_selection_mode_enum::SupportSelectionModeEnum;

struct Fixture {
    option: bool,
    mode: SupportSelectionModeEnum,
    friends_only: bool,
    screen_remains: bool,
    iterations: u32,
    fallback: Option<SupportSelectionModeEnum>,
}

impl Default for Fixture {
    fn default() -> Self {
        Fixture {
            option: true,
            mode: SupportSelectionModeEnum::Preferred,
            friends_only: false,
            screen_remains: false,
            iterations: 1,
            fallback: None,
        }
    }
}

impl Fixture {
    fn sends(&self) -> bool {
        self.mode == SupportSelectionModeEnum::Preferred && self.option && !self.friends_only
    }

    fn recipe(&self) -> String {
        let exit_ms = match (self.sends(), self.iterations) {
            (false, 1) => 400,
            (true, 1) => 1400,
            (true, 2) => 3300,
            other => panic!("{other:?}"),
        };
        let mut text =
            "screen 1280 720\nserver Kr\npref ignore_teapot_storm_pod_usage true\n".to_string();
        text.push_str(&format!("config support_mode \"{:?}\"\n", self.mode));
        text.push_str(&format!(
            "config support_auto_friend_request {}\n",
            self.option
        ));
        text.push_str(&format!(
            "config support_friends_only {}\n",
            self.friends_only
        ));
        if let Some(fallback) = self.fallback {
            text.push_str(&format!("config support_fallback \"{fallback:?}\"\n"));
        }
        text.push_str("frame friend 100\npaste 950 83 SupportExtra\nframe gone 100\n");
        if !self.screen_remains {
            text.push_str("show gone after click 1\n");
        }
        text.push_str(&format!("exit at {exit_ms}\nstep autoBattle\n"));
        text
    }

    fn run(&self) -> AutoBattleRun {
        let run = harness::run_auto_battle_recipe(&self.recipe());
        assert_eq!(run.exit.as_ref().unwrap().reason, ExitReason::Abort);
        run
    }
}

fn trace(run: &AutoBattleRun) -> Vec<String> {
    run.trace
        .iter()
        .zip(run.trace.iter().skip(1))
        .filter_map(|(line, next)| {
            let words: Vec<&str> = line.split(' ').collect();
            words[0].parse::<u64>().ok()?;
            if words[1] == "screenshot" && next == "= autoBattle Abort" {
                return None;
            }
            match (words[1], words[2]) {
                ("screenshot", "friend") => Some("detect:true".to_string()),
                ("screenshot", "gone") => Some("detect:false".to_string()),
                ("click", "980,600") => Some("send".to_string()),
                ("click", "300,600") => Some("reject".to_string()),
                ("click", other) => Some(format!("click:{other}")),
                ("sleep", "1000000000") => Some("wait:1s".to_string()),
                _ => None,
            }
        })
        .collect()
}

fn logs(run: &AutoBattleRun) -> Vec<(bool, bool)> {
    run.trace
        .iter()
        .filter_map(|line| {
            let rest = line.split_once(" log FriendRequest ")?.1;
            let (sent, fallback) = rest.split_once(' ')?;
            Some((sent.parse().unwrap(), fallback.parse().unwrap()))
        })
        .collect()
}

fn screenshots(run: &AutoBattleRun) -> usize {
    run.trace
        .iter()
        .zip(run.trace.iter().skip(1))
        .filter(|(line, next)| line.contains(" screenshot ") && *next != "= autoBattle Abort")
        .count()
}

#[test]
fn disabled_option_rejects_without_waiting_or_rechecking() {
    let run = Fixture {
        option: false,
        ..Fixture::default()
    }
    .run();
    assert_eq!(trace(&run), ["detect:true", "reject"]);
    assert_eq!(logs(&run), [(false, false)]);
}

#[test]
fn every_non_preferred_mode_rejects_even_when_the_option_is_on() {
    let modes: Vec<_> = SupportSelectionModeEnum::ENTRIES
        .iter()
        .copied()
        .filter(|m| *m != SupportSelectionModeEnum::Preferred)
        .collect();
    assert!(!modes.is_empty());
    for mode in modes {
        let run = Fixture {
            mode,
            ..Fixture::default()
        }
        .run();
        assert_eq!(trace(&run), ["detect:true", "reject"], "{mode:?}");
        assert_eq!(logs(&run), [(false, false)], "{mode:?}");
    }
}

#[test]
fn friends_only_rejects_even_when_imported_preferences_enable_requests() {
    let run = Fixture {
        friends_only: true,
        ..Fixture::default()
    }
    .run();
    assert_eq!(trace(&run), ["detect:true", "reject"]);
    assert_eq!(logs(&run), [(false, false)]);
}

#[test]
fn send_waits_then_uses_a_fresh_frame_and_does_not_reject_when_the_screen_is_gone() {
    let run = Fixture::default().run();
    assert_eq!(
        trace(&run),
        ["detect:true", "send", "wait:1s", "detect:false"]
    );
    assert_eq!(logs(&run), [(true, false)]);
    assert_eq!(screenshots(&run), 2);
}

#[test]
fn send_rejects_after_one_second_when_the_screen_remains() {
    let run = Fixture {
        screen_remains: true,
        ..Fixture::default()
    }
    .run();
    assert_eq!(
        trace(&run),
        ["detect:true", "send", "wait:1s", "detect:true", "reject"]
    );
    assert_eq!(logs(&run), [(true, true)]);
}

#[test]
fn preferred_also_sends_for_either_support_fallback_mode() {
    for fallback in [
        SupportSelectionModeEnum::First,
        SupportSelectionModeEnum::Manual,
    ] {
        let run = Fixture {
            fallback: Some(fallback),
            ..Fixture::default()
        }
        .run();
        assert_eq!(logs(&run), [(true, false)], "{fallback:?}");
    }
}

#[test]
fn later_detections_can_send_again_without_a_once_per_screen_guard() {
    let run = Fixture {
        screen_remains: true,
        iterations: 2,
        ..Fixture::default()
    }
    .run();
    let attempt = ["detect:true", "send", "wait:1s", "detect:true", "reject"];
    assert_eq!(trace(&run), [attempt, attempt].concat());
    assert_eq!(logs(&run), [(true, true), (true, true)]);
}
