#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

use std::rc::Rc;

use automata::Clock;
use scripts::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use scripts::enums::game_server_enum::{GameServer, GameServers, Jp};
use scripts::modules::battle::Battle;
use scripts::modules::turn_limit_retreat::TurnLimitRetreat;
use scripts::modules::unsupported_settings::SupportedConfig;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::prefs::i_preferences::IPreferences;
use scripts::script_error::ScriptError;

const HEADER: &str = "screen 1280 720\nserver Kr\n";

fn recipe(config: &[&str], steps: &[&str]) -> String {
    let mut text = HEADER.to_string();
    for line in config {
        text.push_str(&format!("config {line}\n"));
    }
    text.push_str("frame battle 30\npaste 1096 638 BattleScreen\n");
    for step in steps {
        text.push_str(&format!("step {step}\n"));
    }
    text
}

fn config_of(json: &str) -> BattleConfig {
    BattleConfig::from_store("", &BattleConfigFile::decode(json).unwrap())
}

fn retreat_config(server_turns: i32, stop_after_streak: bool, streak_count: i32) -> BattleConfig {
    config_of(&format!(
        r#"{{"turn_limit_retreat_enabled": true, "turn_limit_retreat_turns": "{server_turns}", "turn_limit_retreat_stop_after_streak": {stop_after_streak}, "turn_limit_retreat_streak_count": {streak_count}}}"#
    ))
}

fn refused(setting: UnsupportedSetting) -> ScriptError {
    ScriptError::BattleExit(ExitReason::UnsupportedSetting(setting))
}

#[test]
fn a_refused_setting_ends_the_battle_before_any_screenshot_or_tap() {
    for (config, name) in [
        (
            vec![r#"command_start_mode "CardCount""#],
            "UnsupportedSetting",
        ),
        (
            vec![
                "turn_limit_retreat_enabled true",
                r#"turn_limit_retreat_turns "4""#,
            ],
            "UnsupportedSetting",
        ),
    ] {
        let trace = harness::run(&recipe(&config, &["battleLoop"]));
        assert_eq!(trace, vec![format!("= error {name}")], "{config:?}");
    }
    let accepted = harness::run(&recipe(
        &[
            "turn_limit_retreat_enabled true",
            r#"turn_limit_retreat_turns "0""#,
        ],
        &["isIdle"],
    ));
    assert_eq!(accepted.last().map(String::as_str), Some("= end"));
}

#[test]
fn battle_new_checks_again_with_the_server_of_the_preferences() {
    let config = retreat_config(4, false, 3);
    let checked_for_en = SupportedConfig::check(&config, GameServers::DEFAULT);
    assert!(checked_for_en.is_ok());
    assert_eq!(
        SupportedConfig::check(&config, GameServer::Kr).err(),
        Some(ExitReason::UnsupportedSetting(
            UnsupportedSetting::TurnLimitRetreat
        ))
    );
    let host = harness::Host::new(&recipe(&[], &[]));
    harness::with_harness(&host, |r| {
        let clock: Rc<dyn Clock> = Rc::clone(&host) as Rc<dyn Clock>;
        let result = Battle::new(r.fgo, checked_for_en.unwrap(), clock);
        assert_eq!(
            result.err(),
            Some(refused(UnsupportedSetting::TurnLimitRetreat))
        );
    });
    assert!(host.trace().is_empty(), "{:?}", host.trace());
}

#[test]
fn battle_with_a_turn_limit_is_refused_before_turn_four_can_start() {
    let config = retreat_config(4, false, 3);
    assert_eq!(
        SupportedConfig::check(&config, GameServer::Kr).err(),
        Some(ExitReason::UnsupportedSetting(
            UnsupportedSetting::TurnLimitRetreat
        ))
    );
    let mut retreat = TurnLimitRetreat::new(&config, GameServer::Kr);
    assert!(!retreat.should_retreat(3));
    assert!(retreat.should_retreat(4));
}

#[test]
fn the_stop_after_this_run_switch_reaches_the_battle_from_another_thread() {
    let host = harness::Host::new(&recipe(&[], &[]));
    let switch = host.prefs.stop_after_this_run_switch();
    assert!(!host.prefs.stop_after_this_run());
    std::thread::spawn(move || switch.set(true)).join().unwrap();
    assert!(host.prefs.stop_after_this_run());
    harness::with_harness(&host, |r| {
        let config = BattleConfig::from_store("", &BattleConfigFile::decode("{}").unwrap());
        let clock: Rc<dyn Clock> = Rc::clone(&host) as Rc<dyn Clock>;
        let supported = SupportedConfig::check(&config, GameServer::Kr).unwrap();
        let mut battle = Battle::new(r.fgo, supported, clock).unwrap();
        assert!(!r.fgo.prefs.stop_after_this_run());
        battle.reset_state().unwrap();
        let switch = host.prefs.stop_after_this_run_switch();
        std::thread::spawn(move || switch.set(true)).join().unwrap();
        assert_eq!(
            battle.reset_state(),
            Err(ScriptError::BattleExit(ExitReason::StopAfterThisRun))
        );
        assert!(!r.fgo.prefs.stop_after_this_run());
        assert_eq!(battle.reset_state(), Ok(()));
    });
}

fn with_battle(
    config: &BattleConfig,
    body: impl FnOnce(&mut Battle<'_, harness::Api<'_>>, &harness::Host),
) {
    let host = harness::Host::new(&recipe(&[], &[]));
    harness::with_harness(&host, |r| {
        let clock: Rc<dyn Clock> = Rc::clone(&host) as Rc<dyn Clock>;
        let supported = SupportedConfig::check(config, GameServer::Kr).unwrap();
        let mut battle = Battle::new(r.fgo, supported, clock).unwrap();
        body(&mut battle, &host);
    });
}

#[test]
fn a_retreat_leaves_runs_the_run_limit_and_turn_statistics_unchanged() {
    with_battle(&retreat_config(0, false, 3), |battle, host| {
        battle.state_mut().next_stage();
        battle.state_mut().next_turn();
        battle.state_mut().next_turn();
        battle.abandon_run();
        assert_eq!(battle.state().runs(), 0);
        assert_eq!(battle.state().stage(), -1);
        assert_eq!(battle.state().run_total_turns(), 0);
        assert_eq!(battle.state().max_turns_per_run(), 0);
        battle.reset_state().unwrap();
        assert_eq!(battle.state().runs(), 0);
        assert_eq!(host.prefs.completed_runs(), None);
    });
}

#[test]
fn a_wipe_does_not_reset_the_streak_a_cleared_run_does() {
    with_battle(&retreat_config(0, true, 3), |battle, _| {
        battle.turn_limit_retreat_mut().record_wipe_withdraw();
        battle.turn_limit_retreat_mut().record_wipe_withdraw();
        assert_eq!(battle.turn_limit_retreat().streak(), 2);
        battle.state_mut().next_stage();
        battle.abandon_run();
        battle.reset_state().unwrap();
        assert_eq!(battle.turn_limit_retreat().streak(), 2);
        battle.turn_limit_retreat_mut().on_run_cleared();
        assert_eq!(battle.turn_limit_retreat().streak(), 0);
    });
}

#[test]
fn a_cleared_run_through_reset_state_resets_the_streak_and_counts_the_run() {
    with_battle(&retreat_config(0, true, 3), |battle, host| {
        battle.turn_limit_retreat_mut().record_wipe_withdraw();
        battle.state_mut().next_stage();
        battle.reset_state().unwrap();
        assert_eq!(battle.turn_limit_retreat().streak(), 0);
        assert_eq!(battle.state().runs(), 1);
        assert_eq!(host.prefs.completed_runs(), Some(1));
    });
}

#[test]
fn limit_of_four_retreats_on_turn_four_and_not_on_turn_three() {
    let mut retreat = TurnLimitRetreat::new(&retreat_config(4, false, 3), GameServer::Kr);
    assert!(!retreat.should_retreat(3));
    assert!(!retreat.pending());
    assert!(retreat.should_retreat(4));
    assert!(retreat.pending());
}

#[test]
fn not_triggered_when_off_in_the_weekly_route_or_on_other_servers() {
    let off =
        config_of(r#"{"turn_limit_retreat_enabled": false, "turn_limit_retreat_turns": "4"}"#);
    assert!(!TurnLimitRetreat::new(&off, GameServer::Kr).should_retreat(9));
    let mut weekly = TurnLimitRetreat::new(&retreat_config(4, false, 3), GameServer::Kr);
    weekly.disabled = true;
    assert!(!weekly.should_retreat(9));
    for server in GameServers::VALUES {
        if matches!(server, GameServer::Kr | GameServer::Jp(_)) {
            continue;
        }
        let mut retreat = TurnLimitRetreat::new(&retreat_config(4, false, 3), server);
        assert!(!retreat.should_retreat(9), "{server:?}");
        assert!(!retreat.pending());
    }
    assert!(
        TurnLimitRetreat::new(&retreat_config(4, false, 3), GameServer::Jp(Jp::Original))
            .should_retreat(4)
    );
}

#[test]
fn zero_turns_never_retreats_on_a_turn() {
    let mut retreat = TurnLimitRetreat::new(&retreat_config(0, false, 3), GameServer::Kr);
    for turn in 1..=20 {
        assert!(!retreat.should_retreat(turn));
    }
    assert!(!retreat.pending());
}

#[test]
fn other_servers_treat_a_stored_turn_count_as_zero() {
    for server in GameServers::VALUES {
        if matches!(server, GameServer::Kr | GameServer::Jp(_)) {
            continue;
        }
        let mut retreat = TurnLimitRetreat::new(&retreat_config(6, false, 3), server);
        assert_eq!(retreat.limit_turns(), 0, "{server:?}");
        for turn in 1..=20 {
            assert!(!retreat.should_retreat(turn));
        }
    }
    assert_eq!(
        TurnLimitRetreat::new(&retreat_config(6, false, 3), GameServer::Kr).limit_turns(),
        6
    );
}

#[test]
fn wipes_in_a_row_stop_on_the_streak_count_only_with_the_checkbox() {
    let mut on = TurnLimitRetreat::new(&retreat_config(0, true, 3), GameServer::Kr);
    on.record_wipe_withdraw();
    assert_eq!(on.check_streak(), Ok(()));
    on.record_wipe_withdraw();
    assert_eq!(on.check_streak(), Ok(()));
    on.record_wipe_withdraw();
    assert_eq!(
        on.check_streak(),
        Err(ExitReason::TurnLimitRetreatStreak(3))
    );
    assert_eq!(
        (on.count(), on.wipe_count(), on.turn_limit_count()),
        (3, 3, 0)
    );

    let mut below_one = TurnLimitRetreat::new(&retreat_config(0, true, 0), GameServer::Kr);
    below_one.record_wipe_withdraw();
    assert_eq!(
        below_one.check_streak(),
        Err(ExitReason::TurnLimitRetreatStreak(1))
    );

    let mut off = TurnLimitRetreat::new(&retreat_config(0, false, 1), GameServer::Kr);
    for _ in 0..30 {
        off.record_wipe_withdraw();
        assert_eq!(off.check_streak(), Ok(()));
    }
    assert_eq!(off.streak(), 30);
}
