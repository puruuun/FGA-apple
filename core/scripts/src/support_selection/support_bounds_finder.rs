use automata::{AutomataApi, Region};

use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::modules::support::SUPPORT_REGION_TOOL_SIMILARITY;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupportBounds {
    pub region: Region,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SupportBoundsFinder;

impl SupportBoundsFinder {
    pub fn new() -> Self {
        Self
    }

    pub fn all<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<Vec<SupportBounds>> {
        let support = &fgo.locations.support;
        let image = fgo.images.get(Images::SupportConfirmSetupButton, None)?;
        let found = fgo.api.find_all(
            support.confirm_setup_button_region,
            &image,
            Some(SUPPORT_REGION_TOOL_SIMILARITY),
        )?;
        let defaults = support.default_bounds;
        let mut bounds = found
            .iter()
            .map(|it| {
                Ok(SupportBounds {
                    region: Region::new(
                        defaults.x(),
                        it.region.y().wrapping_sub(70),
                        defaults.width(),
                        defaults.height(),
                    )?,
                })
            })
            .collect::<ScriptResult<Vec<_>>>()?;
        bounds.sort_by(|a, b| a.region.compare_to(&b.region));
        Ok(bounds)
    }
}
