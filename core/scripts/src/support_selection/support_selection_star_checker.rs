use std::time::Duration;

use automata::{AutomataApi, Region};

use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SupportSelectionStarChecker;

impl SupportSelectionStarChecker {
    pub fn new() -> Self {
        Self
    }

    pub fn is_star_present<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        region: Region,
    ) -> ScriptResult<bool> {
        let mlb_similarity = fgo.prefs.support().mlb_similarity;
        let image = fgo.images.get(Images::LimitBroken, None)?;
        Ok(fgo
            .api
            .exists(region, &image, Duration::ZERO, Some(mlb_similarity))?)
    }
}
