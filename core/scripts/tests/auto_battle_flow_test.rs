#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

use std::collections::HashSet;

use harness::AutoBattleRun;
use scripts::entrypoints::auto_battle::ExitReason;
use scripts::enums::game_server_enum::GameServers;

const SERVER_KEYS: [&str; 7] = ["en", "en_bfgo", "jp", "jp_bfgo", "cn", "tw", "kr"];

fn wait_label(nanos: u64) -> Option<&'static str> {
    match nanos {
        500_000_000 => Some("wait:500ms"),
        1_000_000_000 => Some("wait:1s"),
        2_000_000_000 => Some("wait:2s"),
        2_500_000_000 => Some("wait:2.5s"),
        4_000_000_000 => Some("wait:4s"),
        5_000_000_000 => Some("wait:5s"),
        _ => None,
    }
}

fn runs_announced(run: &AutoBattleRun, time: u64) -> i32 {
    run.notified
        .iter()
        .filter(|(at, text)| *at <= time && text.starts_with("BetweenRuns"))
        .map(|(_, text)| {
            text.split("runs: ")
                .nth(1)
                .unwrap()
                .split([',', ' '])
                .next()
                .unwrap()
                .parse::<i32>()
                .unwrap()
        })
        .next_back()
        .unwrap_or(0)
}

fn labels(run: &AutoBattleRun, screenshots_as_repeat_finds: bool) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (index, line) in run.trace.iter().enumerate() {
        let words: Vec<&str> = line.split(' ').collect();
        let Ok(time) = words[0].parse::<u64>() else {
            continue;
        };
        let label = match words[1] {
            "click" => Some(match words[2] {
                "639,562" => format!("close:{}", runs_announced(run, time)),
                "1145,220" => format!("quest:{}", runs_announced(run, time)),
                "1200,675" => "start".to_string(),
                "640,250" => "support".to_string(),
                "490,50" => "party".to_string(),
                "640,50" => format!("popup:{}", words[3].trim_start_matches('x')),
                "900,575" => "click:repeat".to_string(),
                other => format!("click:{other}"),
            }),
            "sleep" => wait_label(words[2].parse().unwrap()).map(str::to_string),
            "screenshot" if screenshots_as_repeat_finds => Some("find:repeat".to_string()),
            _ => None,
        };
        if let Some(label) = label {
            out.push((index, label));
        }
    }
    out
}

fn from_first(labels: &[(usize, String)], prefix: &str) -> Vec<String> {
    let start = labels
        .iter()
        .position(|(_, l)| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no {prefix}"));
    labels[start..].iter().map(|(_, l)| l.clone()).collect()
}

fn from_last(labels: &[(usize, String)], prefix: &str) -> Vec<String> {
    let start = labels
        .iter()
        .rposition(|(_, l)| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no {prefix}"));
    labels[start..].iter().map(|(_, l)| l.clone()).collect()
}

fn committed(name: &str) -> AutoBattleRun {
    let (recipe, _) = harness::scenario(name);
    harness::run_auto_battle_recipe(&recipe)
}

fn reason(run: &AutoBattleRun) -> ExitReason {
    run.exit.as_ref().unwrap().reason.clone()
}

fn times_ran(run: &AutoBattleRun) -> i32 {
    run.exit.as_ref().unwrap().state.times_ran
}

fn screenshots_after_last_quest_wait(run: &AutoBattleRun) -> Vec<String> {
    let all = labels(run, false);
    let (quest, _) = all
        .iter()
        .rev()
        .find(|(_, l)| l.starts_with("quest:"))
        .unwrap();
    run.trace[*quest + 2..].to_vec()
}

#[test]
fn bottom_centre_dialog_closes_without_exiting_and_next_menu_counts_the_battle_exactly_once_on_every_server()
 {
    let mut servers = HashSet::new();
    for key in SERVER_KEYS {
        let name = format!("auto_battle_pods_dialog_{key}");
        let (recipe, _) = harness::scenario(&name);
        servers.insert(harness::Recipe::parse(&recipe).server);
        let run = harness::run_auto_battle_recipe(&recipe);
        assert_eq!(reason(&run), ExitReason::Abort, "{name}");
        assert_eq!(
            from_first(&labels(&run, false), "close:"),
            ["close:0", "wait:500ms", "quest:1", "wait:2.5s"],
            "{name}"
        );
        assert_eq!(times_ran(&run), 1, "{name}");
        assert_eq!(run.completed_runs, Some(1), "{name}");
    }
    assert_eq!(servers, GameServers::VALUES.into_iter().collect());
}

#[test]
fn out_of_pods_stops_at_the_next_quest_tap_with_the_completed_battle_counted_once() {
    let run = committed("auto_battle_out_of_pods_dialog_fourth_run");
    assert_eq!(reason(&run), ExitReason::LimitRuns(4));
    assert_eq!(times_ran(&run), 4);
    assert_eq!(
        from_last(&labels(&run, false), "close:"),
        ["close:3", "wait:500ms", "quest:4", "wait:2.5s"]
    );
    let after = screenshots_after_last_quest_wait(&run);
    assert_eq!(after.len(), 5, "{after:?}");
    assert!(after[0].ends_with(" screenshot outofpods"), "{after:?}");
    assert_eq!(after[1], "= autoBattle LimitRuns");
}

#[test]
fn out_of_pods_at_quest_start_retains_the_current_count_and_the_single_check_after_two_point_five_seconds()
 {
    for (runs, name) in [
        (0, "auto_battle_out_of_pods"),
        (3, "auto_battle_out_of_pods_after_three_runs"),
    ] {
        let run = committed(name);
        assert_eq!(reason(&run), ExitReason::LimitRuns(runs), "{name}");
        assert_eq!(times_ran(&run), runs, "{name}");
        assert_eq!(
            from_last(&labels(&run, false), "quest:"),
            [format!("quest:{runs}"), "wait:2.5s".to_string()],
            "{name}"
        );
        let after = screenshots_after_last_quest_wait(&run);
        assert_eq!(after.len(), 5, "{name}: {after:?}");
        assert!(after[0].ends_with(" screenshot outofpods"), "{name}");
    }
}

#[test]
fn support_to_party_items_and_start_has_the_same_fixed_waits_on_every_server() {
    let kotlin = [
        "support", "wait:4s", "party", "wait:1s", "items", "wait:1s", "start", "wait:2s", "wait:5s",
    ];
    let without_items: Vec<&str> = kotlin.into_iter().filter(|l| *l != "items").collect();
    let mut servers = HashSet::new();
    for key in SERVER_KEYS {
        let name = format!("auto_battle_support_launch_{key}");
        let (recipe, _) = harness::scenario(&name);
        servers.insert(harness::Recipe::parse(&recipe).server);
        let run = harness::run_auto_battle_recipe(&recipe);
        assert_eq!(reason(&run), ExitReason::Abort, "{name}");
        assert_eq!(
            from_first(&labels(&run, false), "support"),
            without_items,
            "{name}"
        );
    }
    assert_eq!(servers, GameServers::VALUES.into_iter().collect());
}

#[test]
fn continuing_after_support_does_not_select_a_party_or_launch_again() {
    let run = committed("auto_battle_continue_support");
    assert_eq!(reason(&run), ExitReason::Abort);
    assert_eq!(
        from_first(&labels(&run, false), "support"),
        ["support", "wait:500ms"]
    );
}

fn repeat_recipe(popups: bool, vanish: bool, exit_ms: u64) -> String {
    let mut text = "screen 1280 720\nserver Kr\npref ignore_teapot_storm_pod_usage true\nconfig support_mode \"First\"\n".to_string();
    if popups {
        text.push_str("pref mission_popup_clear true\npref mission_popup_clear_seconds 2\n");
    }
    text.push_str("clickCost 640 50 800\nframe repeat 100\npaste 825 556 Repeat\n");
    if vanish {
        text.push_str("frame none 100\nshow none after click 1\nshow repeat at 2700\n");
    }
    text.push_str(&format!("exit at {exit_ms}\nstep autoBattle\n"));
    text
}

fn until_quest_wait(run: &AutoBattleRun) -> Vec<String> {
    let all: Vec<String> = labels(run, true).into_iter().map(|(_, l)| l).collect();
    let end = all.iter().position(|l| l == "wait:2.5s").unwrap();
    all[..=end].to_vec()
}

#[test]
fn repeat_quest_clears_mission_popups_before_looking_up_and_clicking_repeat_when_switch_is_on() {
    let run = harness::run_auto_battle_recipe(&repeat_recipe(true, false, 4000));
    assert_eq!(reason(&run), ExitReason::Abort);
    assert_eq!(
        until_quest_wait(&run),
        [
            "find:repeat",
            "popup:10",
            "popup:10",
            "popup:10",
            "find:repeat",
            "click:repeat",
            "wait:2.5s"
        ]
    );
}

#[test]
fn repeat_quest_skips_mission_popup_taps_when_switch_is_off() {
    let run = harness::run_auto_battle_recipe(&repeat_recipe(false, false, 1000));
    assert_eq!(reason(&run), ExitReason::Abort);
    assert_eq!(
        until_quest_wait(&run),
        ["find:repeat", "find:repeat", "click:repeat", "wait:2.5s"]
    );
}

#[test]
fn repeat_quest_does_not_click_repeat_when_button_vanishes_after_popup_taps_and_does_not_re_tap_on_next_loop()
 {
    let run = harness::run_auto_battle_recipe(&repeat_recipe(true, true, 5000));
    assert_eq!(reason(&run), ExitReason::Abort);
    assert_eq!(
        until_quest_wait(&run),
        [
            "find:repeat",
            "popup:10",
            "popup:10",
            "popup:10",
            "find:repeat",
            "wait:500ms",
            "find:repeat",
            "find:repeat",
            "click:repeat",
            "wait:2.5s",
        ]
    );
}
