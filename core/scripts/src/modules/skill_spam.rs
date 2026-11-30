use std::time::Duration;

use automata::{AutomataApi, Pattern};

use super::battle_execution::BattleExecution;
use super::caster::CasterOps;
use super::servant_tracker::ServantTracker;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::models::battle::battle_state::BattleState;
use crate::models::field_slot::FieldSlot;
use crate::models::model_error::ModelError;
use crate::models::servant_target::ServantTarget;
use crate::models::spam_config::{SkillSpamConfig, SkillSpamTarget};
use crate::script_error::ScriptResult;

pub const SKILL_SPAM_DELAY: Duration = Duration::from_millis(250);

fn determine_target(config: &SkillSpamConfig, field_slot: FieldSlot) -> Option<ServantTarget> {
    match config.target {
        SkillSpamTarget::None => None,
        SkillSpamTarget::SelfTarget => Some(match field_slot {
            FieldSlot::A => ServantTarget::A,
            FieldSlot::B => ServantTarget::B,
            FieldSlot::C => ServantTarget::C,
        }),
        SkillSpamTarget::Slot1 => Some(ServantTarget::A),
        SkillSpamTarget::Slot2 => Some(ServantTarget::B),
        SkillSpamTarget::Slot3 => Some(ServantTarget::C),
        SkillSpamTarget::Left => Some(ServantTarget::Left),
        SkillSpamTarget::Right => Some(ServantTarget::Right),
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SkillSpam;

impl SkillSpam {
    pub fn new() -> Self {
        Self
    }

    pub fn spam_skills<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &mut ServantTracker<A::Pattern>,
        state: &BattleState<A::Pattern>,
        execution: &BattleExecution,
        caster: &impl CasterOps<A>,
    ) -> ScriptResult<()>
    where
        A::Pattern: Pattern,
    {
        for servant_slot in FieldSlot::LIST {
            let skills = servant_slot.skills();
            let Some(team_slot) = tracker.deployed().get(servant_slot).copied() else {
                continue;
            };
            let servant_spam_config = execution.spam.get(team_slot);

            for (skill_index, skill_spam_config) in servant_spam_config.skills.iter().enumerate() {
                if caster.can_spam(skill_spam_config.spam, state)
                    && skill_spam_config
                        .waves
                        .contains(&state.command_stage().wrapping_add(1))
                {
                    let Some(skill) = skills.get(skill_index).copied() else {
                        return Err(ModelError::IndexOutOfBounds(format!(
                            "Index {skill_index} out of bounds for length {}",
                            skills.len()
                        ))
                        .into());
                    };
                    let present =
                        match tracker
                            .check_images
                            .get(team_slot)
                            .and_then(|data| data.skills.get(skill_index))
                        {
                            Some(skill_image) => {
                                fgo.api.wait(SKILL_SPAM_DELAY, true)?;

                                Some(fgo.api.contains(
                                    fgo.locations.battle.image_region(skill)?,
                                    skill_image,
                                )?)
                            }
                            None => None,
                        };

                    if present == Some(true) {
                        let target = determine_target(skill_spam_config, servant_slot);
                        let targets: Vec<ServantTarget> = target.into_iter().collect();

                        caster.cast_servant_skill(fgo, tracker, skill, &targets)?;
                    }
                }
            }
        }
        Ok(())
    }
}
