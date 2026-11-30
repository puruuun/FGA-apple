#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use scripts::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use scripts::enums::command_start_mode::CommandStartMode;
use scripts::enums::game_server_enum::{GameServer, GameServers};
use scripts::modules::battle_execution::BattleExecution;
use scripts::modules::command_start_gate::CommandStartGate;
use scripts::modules::turn_limit_retreat::TurnLimitRetreat;
use scripts::modules::unsupported_settings::{
    refuse_card_count_start, refuse_turn_limit_retreat, refuse_unsupported,
};
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::script_error::ScriptError;

fn config_of(json: &str) -> BattleConfig {
    BattleConfig::from_store("", &BattleConfigFile::decode(json).unwrap())
}

fn retreat_config(enabled: bool, turns: i32) -> BattleConfig {
    config_of(&format!(
        r#"{{"turn_limit_retreat_enabled": {enabled}, "turn_limit_retreat_turns": "{turns}"}}"#
    ))
}

fn refused(setting: UnsupportedSetting) -> ExitReason {
    ExitReason::UnsupportedSetting(setting)
}

struct KotlinRetreat {
    server: GameServer,
    enabled: bool,
    turns: i32,
    supported: bool,
    is_enabled: bool,
    limit_turns: i32,
    retreats_at: Vec<i32>,
}

fn kotlin_cases() -> Vec<KotlinRetreat> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/traces/turn_limit_retreat.txt");
    let text = fs::read_to_string(&path).unwrap();
    text.lines()
        .map(|line| {
            let (server, rest) = line.split_once(" enabled=").unwrap();
            let mut fields = std::collections::HashMap::new();
            fields.insert("enabled", rest.split(' ').next().unwrap());
            for word in rest.split(' ').skip(1) {
                let (key, value) = word.split_once('=').unwrap();
                fields.insert(key, value);
            }
            KotlinRetreat {
                server: GameServers::deserialize(server).unwrap(),
                enabled: fields["enabled"] == "true",
                turns: fields["turns"].parse().unwrap(),
                supported: fields["supported"] == "true",
                is_enabled: fields["isEnabled"] == "true",
                limit_turns: fields["limitTurns"].parse().unwrap(),
                retreats_at: match fields["retreatsAt"] {
                    "-" => Vec::new(),
                    list => list.split(',').map(|n| n.parse().unwrap()).collect(),
                },
            }
        })
        .collect()
}

#[test]
fn the_retreat_decision_equals_kotlin_for_every_server_switch_and_turn_count() {
    let cases = kotlin_cases();
    assert_eq!(cases.len(), 70);
    for case in &cases {
        let config = retreat_config(case.enabled, case.turns);
        let retreat = TurnLimitRetreat::new(&config, case.server);
        let label = format!("{} {} {}", case.server, case.enabled, case.turns);
        assert_eq!(retreat.is_supported_server(), case.supported, "{label}");
        assert_eq!(retreat.is_enabled(), case.is_enabled, "{label}");
        assert_eq!(retreat.limit_turns(), case.limit_turns, "{label}");
        let at: Vec<i32> = (0..=12)
            .filter(|turn| retreat.would_retreat(*turn))
            .collect();
        assert_eq!(at, case.retreats_at, "{label}");
    }
}

#[test]
fn the_retreat_is_refused_exactly_where_kotlin_would_retreat() {
    let mut refusals = 0;
    for case in kotlin_cases() {
        let config = retreat_config(case.enabled, case.turns);
        let result = refuse_turn_limit_retreat(&config, case.server);
        let label = format!("{} {} {}", case.server, case.enabled, case.turns);
        if case.retreats_at.is_empty() {
            assert_eq!(result, Ok(()), "{label}");
            assert_eq!(refuse_unsupported(&config, case.server), Ok(()), "{label}");
        } else {
            assert_eq!(
                result,
                Err(refused(UnsupportedSetting::TurnLimitRetreat)),
                "{label}"
            );
            refusals += 1;
        }
    }
    assert_eq!(refusals, 9);
}

#[test]
fn enabled_with_zero_turns_is_withdraw_on_wipe_and_accepted_on_every_server() {
    let config = retreat_config(true, 0);
    for server in GameServers::VALUES {
        assert_eq!(refuse_unsupported(&config, server), Ok(()), "{server}");
        assert!(TurnLimitRetreat::new(&config, server).is_enabled());
    }
    assert!(BattleExecution::new(&config).is_ok());
    assert!(CommandStartGate::new(&config).is_ok());
}

#[test]
fn turns_above_zero_are_refused_on_kr_and_jp_and_accepted_elsewhere() {
    let config = retreat_config(true, 4);
    for server in GameServers::VALUES {
        let expected = match server {
            GameServer::Kr | GameServer::Jp(_) => {
                Err(refused(UnsupportedSetting::TurnLimitRetreat))
            }
            _ => Ok(()),
        };
        assert_eq!(refuse_unsupported(&config, server), expected, "{server}");
    }
    let message = refused(UnsupportedSetting::TurnLimitRetreat).to_string();
    assert!(message.contains("turn_limit_retreat_turns"));
    assert!(message.contains("turn_limit_retreat_enabled"));
}

#[test]
fn disabled_retreat_is_accepted_whatever_the_turns() {
    for turns in [0, 1, 7] {
        let config = retreat_config(false, turns);
        for server in GameServers::VALUES {
            assert_eq!(
                refuse_unsupported(&config, server),
                Ok(()),
                "{server} {turns}"
            );
            assert!(!TurnLimitRetreat::new(&config, server).is_enabled());
        }
    }
}

#[test]
fn the_default_battle_config_is_accepted() {
    let config = config_of("{}");
    assert_eq!(refuse_unsupported(&config, GameServer::Kr), Ok(()));
    assert!(BattleExecution::new(&config).is_ok());
    assert!(CommandStartGate::new(&config).is_ok());
}

#[test]
fn a_card_count_start_is_refused_by_name() {
    let config = config_of(r#"{"command_start_mode": "CardCount"}"#);
    let expected = refused(UnsupportedSetting::CardCountStart);

    assert_eq!(refuse_card_count_start(&config), Err(expected.clone()));
    assert_eq!(
        refuse_unsupported(&config, GameServer::Tw),
        Err(expected.clone())
    );
    assert_eq!(
        BattleExecution::new(&config).err(),
        Some(ScriptError::BattleExit(expected.clone()))
    );
    assert_eq!(CommandStartGate::new(&config).err(), Some(expected.clone()));
    assert!(expected.to_string().contains("command_start_mode"));
}

#[test]
fn settings_the_basic_battle_never_reads_are_not_refused() {
    let config = config_of(
        r#"{"secondary_start_enabled": true, "tertiary_start_enabled": true, "turn_limit_retreat_turns": "5", "turn_limit_retreat_stop_after_streak": true}"#,
    );
    assert_eq!(config.command_start_mode, CommandStartMode::Basic);
    assert_eq!(refuse_unsupported(&config, GameServer::Kr), Ok(()));
    assert!(BattleExecution::new(&config).is_ok());
}

#[test]
fn the_refusal_comes_before_a_broken_skill_command() {
    let mut config = config_of(r#"{"command_start_mode": "CardCount"}"#);
    config.execution.skill_command = "!".to_string();
    assert_eq!(
        BattleExecution::new(&config).err(),
        Some(ScriptError::BattleExit(refused(
            UnsupportedSetting::CardCountStart
        )))
    );
    config.command_start_mode = CommandStartMode::Basic;
    assert!(matches!(
        BattleExecution::new(&config).err(),
        Some(ScriptError::BattleExit(ExitReason::SkillCommandParseError(
            _
        )))
    ));
}
