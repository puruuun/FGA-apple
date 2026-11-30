use std::time::Duration;

use automata::AutomataApi;

use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConnectionRetry;

impl ConnectionRetry {
    pub fn new() -> Self {
        Self
    }

    pub fn needs_to_retry<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<bool> {
        let image = fgo.images.get(Images::Retry, None)?;
        Ok(fgo.api.contains(fgo.locations.retry_region, &image)?)
    }

    pub fn retry<A: AutomataApi>(&self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<()> {
        fgo.api.click_region(fgo.locations.retry_region, 1)?;

        fgo.api.wait(Duration::from_secs(2), true)?;
        Ok(())
    }
}
