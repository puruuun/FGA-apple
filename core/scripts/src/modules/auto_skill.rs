use automata::AutomataApi;

use super::battle_execution::BattleExecution;
use super::caster::CasterOps;
use super::servant_tracker::ServantTracker;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::models::auto_skill_action::{AutoSkillAction, ShuffleUntil};
use crate::models::np_usage::NPUsage;
use crate::script_error::ScriptResult;

pub trait ShuffleRunner<P> {
    fn execute(
        &mut self,
        tracker: &mut ServantTracker<P>,
        action: &ShuffleUntil,
    ) -> ScriptResult<()>;
}

impl<P, F: FnMut(&mut ServantTracker<P>, &ShuffleUntil) -> ScriptResult<()>> ShuffleRunner<P>
    for F
{
    fn execute(
        &mut self,
        tracker: &mut ServantTracker<P>,
        action: &ShuffleUntil,
    ) -> ScriptResult<()> {
        self(tracker, action)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AutoSkill;

impl AutoSkill {
    pub fn new() -> Self {
        Self
    }

    fn act<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        caster: &impl CasterOps<A>,
        tracker: &mut ServantTracker<A::Pattern>,
        shuffle_until: &mut impl ShuffleRunner<A::Pattern>,
        action: &AutoSkillAction,
    ) -> ScriptResult<()> {
        match action {
            AutoSkillAction::Atk(_) => Ok(()),
            AutoSkillAction::ShuffleUntil(action) => shuffle_until.execute(tracker, action),
            AutoSkillAction::ServantSkill(action) => {
                caster.cast_servant_skill(fgo, tracker, action.skill, &action.targets)
            }
            AutoSkillAction::MasterSkill(action) => {
                caster.cast_master_skill(fgo, tracker, action.skill, action.target)
            }
            AutoSkillAction::CommandSpell(action) => {
                caster.cast_command_spell(fgo, tracker, action.skill, action.target)
            }
            AutoSkillAction::TargetEnemy(action) => caster.select_enemy_target(fgo, action.enemy),
            AutoSkillAction::OrderChange(action) => caster.order_change(fgo, tracker, action),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn execute<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        execution: &BattleExecution,
        caster: &impl CasterOps<A>,
        tracker: &mut ServantTracker<A::Pattern>,
        shuffle_until: &mut impl ShuffleRunner<A::Pattern>,
        stage: i32,
        turn: i32,
    ) -> ScriptResult<NPUsage> {
        let command_list = execution.active().skill_command.get(stage, turn)?;
        let mut np_usage = NPUsage::none();

        if !command_list.is_empty() {
            for action in command_list {
                if let AutoSkillAction::Atk(atk) = action {
                    np_usage = atk.to_np_usage();
                }

                self.act(fgo, caster, tracker, shuffle_until, action)?;
            }
        }

        Ok(np_usage)
    }
}
