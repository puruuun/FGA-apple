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

#[path = "common/fakes.rs"]
mod fakes;

mod with_modules {
    use super::{battle, config, fakes, profile};
    use fakes::{Call, FakeCaster, World};
    use scripts::enums::command_start_mode::CommandStartMode;
    use scripts::enums::spam_enum::SpamEnum;
    use scripts::kotlin::LinkedSet;
    use scripts::models::battle::command_position::CommandPosition;
    use scripts::models::command_card::NP;
    use scripts::models::servant_target::ServantTarget;
    use scripts::models::skill::Servant;
    use scripts::models::spam_config::{ServantSpamConfig, SkillSpamConfig};
    use scripts::modules::battle_execution::BattleExecution;
    use scripts::modules::servant_tracker::ServantTracker;
    use scripts::modules::skill_spam::SkillSpam;

    #[test]
    fn shuffle_runs_in_command_order_and_preserves_subsequent_direct_cards_or_np_actions() {
        for suffix in ["&ba4", "456"] {
            let mut config = config(profile("d5,e5,#,f5"), CommandStartMode::Basic, true, None);
            config.execution = profile(&format!("b1aH{{8:13}}d2{suffix}"));
            let execution = BattleExecution::new(&config).unwrap();
            let world = World::basic();
            let caster = FakeCaster::new();
            let usage = fakes::auto_skill(&world, &config, &execution, &caster, 0, 0).unwrap();
            let calls = caster.calls.borrow().clone();
            let wanted = [
                Call::ServantSkill(Servant::A2, vec![ServantTarget::A]),
                Call::Shuffle,
                Call::ServantSkill(Servant::B1, vec![ServantTarget::B]),
            ];
            let mut rest = calls.iter();
            assert!(wanted.iter().all(|w| rest.any(|c| c == w)), "{calls:?}");
            if suffix.starts_with('&') {
                assert_eq!(
                    usage.direct_cards.map(|d| d.code().to_string()),
                    Some("ba4".to_string())
                );
            } else {
                let all: LinkedSet<NP> = NP::LIST.into_iter().collect();
                assert_eq!(usage.nps, all);
            }
        }
    }

    #[test]
    fn both_branches_use_the_common_automatic_skill_settings_first_branch() {
        let automatic = ServantSpamConfig {
            skills: vec![SkillSpamConfig {
                spam: SpamEnum::Spam,
                waves: [1].into_iter().collect(),
                ..SkillSpamConfig::default()
            }],
            ..ServantSpamConfig::default()
        };
        let mut config = config(profile("d5,e5,#,f5"), CommandStartMode::Basic, true, None);
        config.spam = vec![automatic];
        let mut execution = BattleExecution::new(&config).unwrap();
        execution.select(0).unwrap();
        let world = World::basic();
        let fgo = world.fgo();
        let mut tracker = ServantTracker::new(&fgo, &battle::battle_config(profile(""))).unwrap();
        let caster = FakeCaster::spamming(SpamEnum::Spam);
        let mut state = fakes::state();
        state.next_stage();
        state.command_position = Some(CommandPosition::at(0, 0));
        SkillSpam::new()
            .spam_skills(&fgo, &mut tracker, &state, &execution, &caster)
            .unwrap();
        assert_eq!(
            caster.count(|call| *call == Call::CanSpam(SpamEnum::Spam)),
            1
        );
    }
}
