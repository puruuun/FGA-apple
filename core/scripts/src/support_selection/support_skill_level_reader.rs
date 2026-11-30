use std::time::Duration;

use automata::AutomataApi;

use super::support_bounds_finder::SupportBounds;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::locations::support_skill_layout::SupportSkillLayout;
use crate::script_error::ScriptResult;

pub const MAX_LEVEL_SIMILARITY: f64 = 0.68;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SupportSkillLevelReader;

impl SupportSkillLevelReader {
    pub fn new() -> Self {
        Self
    }

    pub fn matches(required: &[bool], detected: &[bool]) -> bool {
        required.len() == detected.len()
            && required
                .iter()
                .zip(detected)
                .all(|(need, maxed)| !need || *maxed)
    }

    pub fn read<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        bounds: SupportBounds,
        append: bool,
    ) -> ScriptResult<Vec<bool>> {
        let similarity = fgo.prefs.support_tuning().similarity(MAX_LEVEL_SIMILARITY);
        let image = fgo.images.get(Images::SkillTen, None)?;
        SupportSkillLayout::level_regions(bounds.region, append)?
            .into_iter()
            .map(|region| {
                Ok(fgo
                    .api
                    .exists(region, &image, Duration::ZERO, Some(similarity))?)
            })
            .collect()
    }
}
