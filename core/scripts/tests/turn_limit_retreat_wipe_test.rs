#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

use automata::Transformer;
use scripts::entrypoints::auto_battle::ExitReason;
use scripts::enums::game_server_enum::{GameServer, GameServers};
use scripts::images::Images;
use scripts::modules::turn_limit_retreat::TurnLimitRetreat;
use scripts::modules::withdraw::Withdraw;
use scripts::script_error::ScriptError;

const WIPE_TRACE: [&str; 5] = ["wipe-withdraw", "wait:500ms", "ok", "wait:1s", "wipe-close"];

fn wipe_recipe(server: &str, config: &[&str], withdraw_at: (i32, i32)) -> String {
    let mut text =
        format!("screen 1280 720\nserver {server}\npref ignore_teapot_storm_pod_usage true\n");
    for line in config {
        text.push_str(&format!("config {line}\n"));
    }
    text.push_str(&format!(
        "frame wipe 40\nnoise 0 0 1280 720 30 90 21\npaste {} {} Withdraw\nframe blank 100\nshow blank after click 3\n",
        withdraw_at.0, withdraw_at.1
    ));
    text
}

fn labels(
    host: &harness::Host,
    transform: &dyn Transformer,
    fgo_locations: (automata::Location, automata::Location, automata::Region),
) -> Vec<String> {
    let (accept, close, region) = fgo_locations;
    let accept = transform.to_screen_location(accept).unwrap();
    let close = transform.to_screen_location(close).unwrap();
    let region = transform.to_screen_region(region).unwrap();
    host.trace()
        .iter()
        .filter_map(|line| {
            let words: Vec<&str> = line.split(' ').collect();
            words[0].parse::<u64>().ok()?;
            match words[1] {
                "click" => {
                    let (x, y) = words[2].split_once(',').unwrap();
                    let at = automata::Location::new(x.parse().unwrap(), y.parse().unwrap());
                    Some(if at == accept {
                        "ok".to_string()
                    } else if at == close {
                        "wipe-close".to_string()
                    } else if (region.x()..region.right()).contains(&at.x)
                        && (region.y()..region.bottom()).contains(&at.y)
                    {
                        "wipe-withdraw".to_string()
                    } else {
                        format!("click:{}", words[2])
                    })
                }
                "sleep" => match words[2] {
                    "500000000" => Some("wait:500ms".to_string()),
                    "1000000000" => Some("wait:1s".to_string()),
                    "6000000000" => Some("wait:6s".to_string()),
                    _ => None,
                },
                _ => None,
            }
        })
        .collect()
}

fn withdraw_once(
    recipe: &str,
) -> (
    Result<bool, ScriptError>,
    TurnLimitRetreat,
    Vec<String>,
    Vec<String>,
) {
    let host = harness::Host::new(recipe);
    let config = host.recipe.battle_config();
    let server = host.recipe.server;
    harness::with_harness(&host, |r| {
        let mut retreat = TurnLimitRetreat::new(&config, server);
        let result = Withdraw::new().withdraw(r.fgo, &mut retreat);
        let l = r.fgo.locations;
        let labels = labels(
            r.host,
            r.transform,
            (
                l.withdraw_accept_click,
                l.withdraw_close_click,
                l.withdraw_region,
            ),
        );
        (result, retreat, labels, r.host.trace())
    })
}

#[test]
fn off_stops_a_party_wipe_with_withdraw_disabled_and_taps_nothing() {
    let (result, mut retreat, _, trace) = withdraw_once(&wipe_recipe(
        "Kr",
        &["turn_limit_retreat_enabled false"],
        (599, 340),
    ));
    assert!(matches!(
        result,
        Err(ScriptError::BattleExit(ExitReason::WithdrawDisabled))
    ));
    assert!(trace.is_empty(), "{trace:?}");
    assert!(!retreat.should_retreat(9));
}

#[test]
fn zero_turns_withdraws_on_a_wipe_with_the_old_tap_sequence_and_never_retreats_on_a_turn() {
    let (result, mut retreat, labels, _) = withdraw_once(&wipe_recipe(
        "Kr",
        &[
            "turn_limit_retreat_enabled true",
            "turn_limit_retreat_turns \"0\"",
        ],
        (599, 340),
    ));
    assert!(result.unwrap());
    assert_eq!(labels, WIPE_TRACE);
    assert_eq!(retreat.count(), 1);
    assert_eq!(retreat.wipe_count(), 1);
    assert_eq!(retreat.turn_limit_count(), 0);
    assert_eq!(retreat.streak(), 1);
    for turn in 1..=20 {
        assert!(!retreat.should_retreat(turn));
    }
    assert!(!retreat.pending());
}

#[test]
fn a_wipe_through_the_main_loop_abandons_the_run_and_counts_it_as_a_retreat_not_a_run() {
    let six = wipe_recipe(
        "Kr",
        &[
            "turn_limit_retreat_enabled true",
            "turn_limit_retreat_turns \"6\"",
        ],
        (599, 340),
    ) + "step autoBattle\n";
    let refused = harness::run_auto_battle_recipe(&six);
    assert_eq!(refused.trace, ["= error UnsupportedSetting"]);

    let zero = [
        "screen 1280 720",
        "server Kr",
        "pref ignore_teapot_storm_pod_usage true",
        "config turn_limit_retreat_enabled true",
        "config turn_limit_retreat_turns \"0\"",
        "frame battle 30",
        "paste 1096 638 BattleScreen",
        "noise 812 12 17 27 0 255 61",
        "frame cards 20",
        "paste 83 567 Buster",
        "paste 365 563 Arts",
        "paste 606 565 Quick",
        "frame wipe 40",
        "noise 0 0 1280 720 30 90 21",
        "paste 599 340 Withdraw",
        "frame blank 100",
        "show cards after click 1",
        "show wipe after click 4",
        "show blank after click 7",
        "exit at 6500",
        "step autoBattle",
    ]
    .join("\n");
    let run = harness::run_auto_battle_recipe(&zero);
    assert_eq!(
        run.trace
            .iter()
            .filter(|l| l.contains(" screenshot wipe"))
            .count(),
        2,
        "{:#?}",
        run.trace
    );
    let exit = run.exit.unwrap();
    assert_eq!(exit.reason, ExitReason::Abort);
    assert_eq!(exit.state.wipe_withdraw_count, 1);
    assert_eq!(exit.state.turn_limit_retreat_count, 0);
    assert_eq!(exit.state.times_ran, 0);
    assert_eq!(run.stage, Some(-1));
    assert_eq!(run.completed_runs, None);
}

#[test]
fn three_wipes_in_a_row_through_the_main_loop_end_the_script_with_the_streak_reason() {
    let (recipe, _) = harness::scenario("auto_battle_wipe_streak_same_screen");
    let run = harness::run_auto_battle_recipe(&recipe);
    let exit = run.exit.unwrap();
    assert_eq!(exit.reason, ExitReason::TurnLimitRetreatStreak(3));
    assert_eq!(exit.state.wipe_withdraw_count, 3);
    assert_eq!(exit.state.times_ran, 0);
}

#[test]
fn other_servers_treat_a_stored_turn_count_as_zero_load_no_retreat_image_and_still_withdraw_on_a_wipe()
 {
    let others: Vec<GameServer> = GameServers::VALUES
        .into_iter()
        .filter(|s| !matches!(s, GameServer::Kr | GameServer::Jp(_)))
        .collect();
    let mut covered = Vec::new();
    for key in ["en", "en_bfgo", "cn", "tw"] {
        let (recipe, _) = harness::scenario(&format!("auto_battle_wipe_turns_ignored_{key}"));
        let parsed = harness::Recipe::parse(&recipe);
        let server = parsed.server;
        covered.push(server);
        let config = parsed.battle_config();
        assert_eq!(config.turn_limit_retreat_turns, 6);
        let mut retreat = TurnLimitRetreat::new(&config, server);
        assert_eq!(retreat.limit_turns(), 0, "{server:?}");
        for turn in 1..=20 {
            assert!(!retreat.should_retreat(turn));
        }
        let host = harness::Host::new(&recipe);
        let (done, labels, retreat) = harness::with_harness(&host, |r| {
            let mut retreat = TurnLimitRetreat::new(&config, server);
            let done = Withdraw::new().withdraw(r.fgo, &mut retreat).unwrap();
            let l = r.fgo.locations;
            let labels = labels(
                r.host,
                r.transform,
                (
                    l.withdraw_accept_click,
                    l.withdraw_close_click,
                    l.withdraw_region,
                ),
            );
            (done, labels, retreat)
        });
        assert!(done, "{server:?}");
        assert_eq!(labels, WIPE_TRACE, "{server:?}");
        let opened = host.opened.borrow().clone();
        for image in [Images::TurnLimitRetreat, Images::TurnLimitRetreatConfirm] {
            assert!(
                !opened.iter().any(|path| path.ends_with(image.path())),
                "{server:?} {opened:?}"
            );
        }
        assert!(
            opened
                .iter()
                .any(|path| path.ends_with(Images::Withdraw.path()))
        );
        assert_eq!(retreat.wipe_count(), 1);
    }
    assert_eq!(covered, others);
    let kr = harness::Recipe::parse(&wipe_recipe(
        "Kr",
        &[
            "turn_limit_retreat_enabled true",
            "turn_limit_retreat_turns \"6\"",
        ],
        (599, 340),
    ));
    assert_eq!(
        TurnLimitRetreat::new(&kr.battle_config(), GameServer::Kr).limit_turns(),
        6
    );
}
