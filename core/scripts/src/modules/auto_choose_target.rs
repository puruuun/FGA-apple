use std::time::Duration;

use automata::AutomataApi;

use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::models::battle::battle_state::BattleState;
use crate::models::enemy_target::{EnemyTarget, Normal};
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AutoChooseTarget;

impl AutoChooseTarget {
    pub fn new() -> Self {
        Self
    }

    fn is_priority_target<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        enemy: Normal,
    ) -> ScriptResult<bool> {
        let region = fgo.locations.battle.danger_region(enemy)?;

        let is_danger = fgo
            .api
            .contains(region, &*fgo.images.get(Images::TargetDanger, None)?)?;
        let is_servant = fgo
            .api
            .contains(region, &*fgo.images.get(Images::TargetServant, None)?)?;

        Ok(is_danger || is_servant)
    }

    fn choose_target<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        enemy: Normal,
    ) -> ScriptResult<()> {
        fgo.api.click(
            fgo.locations.battle.locate_enemy(EnemyTarget::from(enemy)),
            1,
        )?;

        fgo.api.wait(Duration::from_millis(500), true)?;

        fgo.api
            .click(fgo.locations.battle.extra_info_window_close_click, 1)?;
        Ok(())
    }

    pub fn choose<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        state: &mut BattleState<A::Pattern>,
    ) -> ScriptResult<()> {
        let mut danger_target: Option<Normal> = None;
        for enemy in EnemyTarget::LIST.iter().rev() {
            if self.is_priority_target(fgo, *enemy)? {
                danger_target = Some(*enemy);
                break;
            }
        }

        let danger = danger_target.map(EnemyTarget::from);
        if let Some(target) = danger_target
            && state.chosen_target() != danger
        {
            self.choose_target(fgo, target)?;
        }

        state.set_chosen_target(danger);
        Ok(())
    }
}
