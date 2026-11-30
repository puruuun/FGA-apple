use automata::AutomataApi;

use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::models::command_card::Face;
use crate::script_error::ScriptResult;

pub const SIMILARITY: f64 = 0.70;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CardSwapIcon;

impl CardSwapIcon {
    pub fn new() -> Self {
        Self
    }

    pub fn is_present<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        card: Face,
    ) -> ScriptResult<bool> {
        Ok(!fgo
            .api
            .find_all(
                fgo.locations.attack.swap_icon_region(card)?,
                &*fgo.images.get(Images::CardSwap, None)?,
                Some(SIMILARITY),
            )?
            .is_empty())
    }

    pub fn score<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        card: Face,
    ) -> ScriptResult<f64> {
        Ok(fgo
            .api
            .find_all(
                fgo.locations.attack.swap_icon_region(card)?,
                &*fgo.images.get(Images::CardSwap, None)?,
                Some(0.01),
            )?
            .iter()
            .map(|found| found.score)
            .reduce(|a, b| {
                if a.is_nan() || b.is_nan() {
                    f64::NAN
                } else {
                    a.max(b)
                }
            })
            .unwrap_or(0.0))
    }
}
