use std::time::Duration;

use automata::AutomataApi;

use super::support_selection_provider::SupportSelectionProvider;
use super::support_selection_result::SupportSelectionResult;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::script_error::ScriptResult;

pub struct FirstSupportSelection<'a, A: AutomataApi> {
    fgo: &'a FgoAutomataApi<'a, A>,
}

impl<'a, A: AutomataApi> FirstSupportSelection<'a, A> {
    pub fn new(fgo: &'a FgoAutomataApi<'a, A>) -> Self {
        Self { fgo }
    }
}

impl<A: AutomataApi> SupportSelectionProvider for FirstSupportSelection<'_, A> {
    fn select(&mut self) -> ScriptResult<SupportSelectionResult> {
        let fgo = self.fgo;
        fgo.api.wait(Duration::from_millis(500), true)?;

        fgo.api
            .click(fgo.locations.support.first_support_click, 1)?;

        let image = fgo.images.get(Images::SupportScreen, None)?;
        let support_picked = fgo.api.wait_vanish(
            fgo.locations.support.screen_check_region,
            &image,
            Duration::from_secs(10),
            Some(0.85),
        )?;

        Ok(if support_picked {
            SupportSelectionResult::Done
        } else {
            SupportSelectionResult::Refresh
        })
    }
}
