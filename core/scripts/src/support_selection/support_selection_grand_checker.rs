use std::time::Duration;

use automata::{AutomataApi, Region};

use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SupportSelectionGrandChecker;

impl SupportSelectionGrandChecker {
    pub fn new() -> Self {
        Self
    }

    pub fn is_grand_present<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        region: Region,
    ) -> ScriptResult<bool> {
        let similarity = fgo
            .prefs
            .support_tuning()
            .default_similarity(|| fgo.prefs.platform_prefs().min_similarity());
        let image = fgo.images.get(Images::GrandCeLabel, None)?;
        Ok(fgo.api.exists(region, &image, Duration::ZERO, similarity)?)
    }
}
