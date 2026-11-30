#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;

use scripts::enums::command_start_mode::CommandStartMode;
use scripts::models::model_error::ModelError;
use scripts::modules::battle_execution::BattleExecution;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::execution_profile::ExecutionProfile;

fn profile(skill_command: &str) -> ExecutionProfile {
    ExecutionProfile {
        skill_command: skill_command.to_string(),
        ..battle::test_execution_profile()
    }
}

fn config(
    second: ExecutionProfile,
    mode: CommandStartMode,
    enabled: bool,
    third: Option<ExecutionProfile>,
) -> BattleConfig {
    let mut config = battle::battle_config(profile("a4"));
    config.secondary_execution = second;
    config.command_start_mode = mode;
    config.secondary_start_enabled = enabled;
    config.tertiary_start_enabled = third.is_some();
    if let Some(third) = third {
        config.tertiary_execution = third;
    }
    config
}

fn is_illegal_argument(result: Result<(), ModelError>) -> bool {
    matches!(result, Err(ModelError::IllegalArgument(_)))
}

#[test]
fn basic_or_single_condition_mode_ignores_an_invalid_unused_second_command() {
    let mut execution =
        BattleExecution::new(&config(profile("!"), CommandStartMode::Basic, true, None)).unwrap();
    assert_eq!(execution.selected_index(), None);
    assert!(is_illegal_argument(execution.select(1)));
}

#[test]
fn the_third_profile_is_ignored_when_the_second_target_is_off_or_in_basic_mode() {
    let mut execution = BattleExecution::new(&config(
        profile("d5,e5,#,f5"),
        CommandStartMode::Basic,
        true,
        Some(profile("!")),
    ))
    .unwrap();
    assert!(is_illegal_argument(execution.select(2)));
}
