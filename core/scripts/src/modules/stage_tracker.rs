use std::time::Duration;

use automata::{AutomataApi, Pattern};

use crate::fgo_automata_api::FgoAutomataApi;
use crate::models::battle::battle_state::BattleState;
use crate::script_error::ScriptResult;

const STAGE_COUNTER_THRESHOLD: f64 = 0.67;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StageTracker;

impl StageTracker {
    pub fn new() -> Self {
        Self
    }

    pub fn check_current_stage<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        state: &mut BattleState<A::Pattern>,
    ) -> ScriptResult<()> {
        if self.did_stage_change(fgo, state)? {
            state.next_stage();

            self.take_stage_snapshot(fgo, state)?;
        }
        Ok(())
    }

    fn did_stage_change<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        state: &BattleState<A::Pattern>,
    ) -> ScriptResult<bool> {
        let Some(snapshot) = state.stage_count_snapshot() else {
            return Ok(true);
        };

        let matched = if fgo.prefs.stage_counter_new() {
            let current = fgo.api.get_pattern(
                fgo.locations.battle.master.stage_count_region()?,
                "STAGE-COUNTER",
            )?;

            let current_with_threshold = current.threshold(STAGE_COUNTER_THRESHOLD)?;

            let mut matches = snapshot.find_matches(
                &current_with_threshold,
                fgo.prefs.platform_prefs().min_similarity(),
            )?;
            match matches.next() {
                Some(found) => {
                    found?;
                    true
                }
                None => false,
            }
        } else {
            fgo.api.exists(
                fgo.locations.battle.master.stage_count_region()?,
                snapshot,
                Duration::ZERO,
                Some(fgo.prefs.stage_counter_similarity()),
            )?
        };

        Ok(!matched)
    }

    fn take_stage_snapshot<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        state: &mut BattleState<A::Pattern>,
    ) -> ScriptResult<()> {
        let snapshot = fgo.api.get_pattern(
            fgo.locations.battle.master.stage_count_region()?,
            &format!("WAVE:{}", state.stage()),
        )?;
        state.set_stage_count_snapshot(Some(snapshot));

        if fgo.prefs.stage_counter_new() {
            let thresholded = state
                .stage_count_snapshot()
                .map(|snapshot| snapshot.threshold(STAGE_COUNTER_THRESHOLD))
                .transpose()?;
            state.set_stage_count_snapshot(thresholded);
        }
        Ok(())
    }
}
