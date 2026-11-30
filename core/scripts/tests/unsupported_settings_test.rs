#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;

use scripts::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use scripts::enums::command_start_mode::CommandStartMode;
use scripts::modules::battle_execution::BattleExecution;
use scripts::modules::command_start_gate::CommandStartGate;
use scripts::modules::unsupported_settings::refuse_unsupported;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::script_error::ScriptError;

fn config_of(json: &str) -> BattleConfig {
    BattleConfig::from_store("", &BattleConfigFile::decode(json).unwrap())
}

fn refused(setting: UnsupportedSetting) -> ExitReason {
    ExitReason::UnsupportedSetting(setting)
}

#[test]
fn the_default_battle_config_is_accepted() {
    let config = config_of("{}");
    assert_eq!(refuse_unsupported(&config), Ok(()));
    assert!(BattleExecution::new(&config).is_ok());
    assert!(CommandStartGate::new(&config).is_ok());
}

#[test]
fn a_card_count_start_is_refused_by_name() {
    let config = config_of(r#"{"command_start_mode": "CardCount"}"#);
    let expected = refused(UnsupportedSetting::CardCountStart);

    assert_eq!(refuse_unsupported(&config), Err(expected.clone()));
    assert_eq!(
        BattleExecution::new(&config).err(),
        Some(ScriptError::BattleExit(expected.clone()))
    );
    assert_eq!(CommandStartGate::new(&config).err(), Some(expected.clone()));
    assert!(expected.to_string().contains("command_start_mode"));
}

#[test]
fn a_turn_limit_retreat_is_refused_by_name() {
    let config = config_of(r#"{"turn_limit_retreat_enabled": true}"#);
    let expected = refused(UnsupportedSetting::TurnLimitRetreat);

    assert_eq!(refuse_unsupported(&config), Err(expected.clone()));
    assert_eq!(
        BattleExecution::new(&config).err(),
        Some(ScriptError::BattleExit(expected.clone()))
    );
    assert_eq!(CommandStartGate::new(&config).err(), Some(expected.clone()));
    assert!(expected.to_string().contains("turn_limit_retreat_enabled"));
}

#[test]
fn settings_the_basic_battle_never_reads_are_not_refused() {
    let config = config_of(
        r#"{"secondary_start_enabled": true, "tertiary_start_enabled": true, "turn_limit_retreat_turns": "5", "turn_limit_retreat_stop_after_streak": true}"#,
    );
    assert_eq!(config.command_start_mode, CommandStartMode::Basic);
    assert_eq!(refuse_unsupported(&config), Ok(()));
    assert!(BattleExecution::new(&config).is_ok());
}

#[test]
fn the_refusal_comes_before_a_broken_skill_command() {
    let mut config = config_of(r#"{"turn_limit_retreat_enabled": true}"#);
    config.execution.skill_command = "!".to_string();
    assert_eq!(
        BattleExecution::new(&config).err(),
        Some(ScriptError::BattleExit(refused(
            UnsupportedSetting::TurnLimitRetreat
        )))
    );
    config.turn_limit_retreat_enabled = false;
    assert!(matches!(
        BattleExecution::new(&config).err(),
        Some(ScriptError::BattleExit(ExitReason::SkillCommandParseError(
            _
        )))
    ));
}
