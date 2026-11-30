use automata::{AutomataApi, Region};

use crate::entrypoints::auto_battle::ExitReason;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::ScriptNotify;
use crate::images::Images;
use crate::locations::script_area_transforms::IScriptAreaTransforms;
use crate::models::battle::battle_state::BattleState;
use crate::prefs::i_preferences::IPreferences;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CeLimitAfter {
    pub should_limit_ces: bool,
    pub limit_ces: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CEDropsTracker {
    count: i32,
}

impl CEDropsTracker {
    pub fn new() -> Self {
        Self { count: 0 }
    }

    pub fn count(&self) -> i32 {
        self.count
    }

    pub fn limit_after(&self, prefs: &dyn IPreferences) -> CeLimitAfter {
        let per_server = prefs.selected_server_config_pref();
        let mut after = CeLimitAfter {
            should_limit_ces: per_server.should_limit_ces,
            limit_ces: per_server.limit_ces,
        };
        if after.should_limit_ces {
            after.limit_ces -= self.count;

            if after.limit_ces <= 0 {
                after.limit_ces = 1;
                after.should_limit_ces = false;
            }
        }
        after
    }

    pub fn look_for_ce_drops<A: AutomataApi>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
        state: &mut BattleState<A::Pattern>,
    ) -> ScriptResult<()> {
        let stars_region = Region::new(40, -40, 80, 40)?;
        let drop_ce = fgo.images.get(Images::DropCE, None)?;
        let mut ce_dropped = 0;
        for found in fgo
            .api
            .find_all(fgo.locations.script_area(), &drop_ce, None)?
        {
            let stars = fgo.images.get(Images::DropCEStars, None)?;
            if fgo
                .api
                .contains(stars_region + found.region.location(), &stars)?
            {
                ce_dropped += 1;
            }
        }

        if ce_dropped > 0 {
            self.count += ce_dropped;

            let per_server = fgo.prefs.selected_server_config_pref();
            if per_server.should_limit_ces && self.count >= per_server.limit_ces {
                state.next_run();

                return Err(ExitReason::LimitCEs(self.count).into());
            }
            fgo.messages.notify(ScriptNotify::CEDropped);
        }
        Ok(())
    }
}
