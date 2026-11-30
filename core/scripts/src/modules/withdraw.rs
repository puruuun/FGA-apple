use std::time::Duration;

use automata::AutomataApi;

use crate::entrypoints::auto_battle::ExitReason;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::modules::turn_limit_retreat::TurnLimitRetreat;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Withdraw;

impl Withdraw {
    pub fn new() -> Self {
        Self
    }

    pub fn needs_to_withdraw<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<bool> {
        let image = fgo.images.get(Images::Withdraw, None)?;
        Ok(fgo.api.contains(fgo.locations.withdraw_region, &image)?)
    }

    pub fn withdraw<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        turn_limit_retreat: &mut TurnLimitRetreat,
    ) -> ScriptResult<bool> {
        if !turn_limit_retreat.is_enabled() {
            return Err(ExitReason::WithdrawDisabled.into());
        }

        let image = fgo.images.get(Images::Withdraw, None)?;
        let Some(withdraw_region) = fgo.api.find(fgo.locations.withdraw_region, &image, None)?
        else {
            return Ok(false);
        };

        fgo.api.click_region(withdraw_region.region, 1)?;

        fgo.api.wait(Duration::from_millis(500), true)?;

        fgo.api.click(fgo.locations.withdraw_accept_click, 1)?;

        fgo.api.wait(Duration::from_secs(1), true)?;

        fgo.api.click(fgo.locations.withdraw_close_click, 1)?;

        turn_limit_retreat.record_wipe_withdraw();
        Ok(true)
    }
}
