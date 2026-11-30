use automata::AutomataApi;

use super::support_bounds_finder::SupportBounds;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::script_error::ScriptResult;
use crate::support_image_kind::SupportImageKind;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FriendSelection;

impl FriendSelection {
    pub fn new() -> Self {
        Self
    }

    pub fn check<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        friend_names: &[String],
        bounds: SupportBounds,
    ) -> ScriptResult<bool> {
        if friend_names.is_empty() {
            return Ok(true);
        }

        let search_region = bounds.region.clip(&fgo.locations.support.friends_region)?;

        let mut patterns = Vec::new();
        for entry in friend_names {
            patterns.extend(
                fgo.images
                    .load_support_pattern(SupportImageKind::Friend, entry)?,
            );
        }
        for pattern in &patterns {
            if fgo.api.contains(search_region, pattern)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
