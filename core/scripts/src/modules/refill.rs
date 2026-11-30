use std::time::Duration;

use automata::AutomataApi;

use crate::entrypoints::auto_battle::ExitReason;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::ScriptNotify;
use crate::images::Images;
use crate::modules::unsupported_settings::RefillPlan;
use crate::prefs::i_preferences::IPreferences;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refill {
    plan: RefillPlan,
    times_refilled: i32,
}

impl Refill {
    pub fn new(plan: RefillPlan) -> Self {
        Self {
            plan,
            times_refilled: 0,
        }
    }

    pub fn times_refilled(&self) -> i32 {
        self.times_refilled
    }

    fn refill_once<A: AutomataApi>(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<()> {
        let per_server_config_pref = fgo.prefs.selected_server_config_pref();

        if let RefillPlan::Copper(copper) = self.plan
            && self.times_refilled < per_server_config_pref.current_apple_count()
        {
            for location in copper.locations(fgo.locations) {
                fgo.api.click(location, 1)?;
            }

            fgo.api.wait(Duration::from_secs(1), true)?;
            fgo.api.click(fgo.locations.stamina_ok_click, 1)?;
            self.times_refilled += 1;

            fgo.api.wait(Duration::from_secs(3), true)?;
        } else if per_server_config_pref.wait_for_ap_regen {
            fgo.api.click(fgo.locations.stamina_close_click, 1)?;

            fgo.messages
                .notify(ScriptNotify::WaitForAPRegen { minutes: 1 });

            fgo.api.wait(Duration::from_secs(60), true)?;
        } else {
            return Err(ExitReason::APRanOut.into());
        }
        Ok(())
    }

    pub fn refill<A: AutomataApi>(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<()> {
        let image = fgo.images.get(Images::Stamina, None)?;
        if fgo
            .api
            .contains(fgo.locations.stamina_screen_region, &image)?
        {
            self.refill_once(fgo)?;
        }
        Ok(())
    }

    pub fn current_apple_count_after(&self, prefs: &dyn IPreferences) -> i32 {
        prefs.selected_server_config_pref().current_apple_count() - self.times_refilled
    }
}
