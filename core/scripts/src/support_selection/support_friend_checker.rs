use automata::AutomataApi;

use super::support_bounds_finder::SupportBounds;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SupportFriendChecker;

impl SupportFriendChecker {
    pub fn new() -> Self {
        Self
    }

    pub fn is_friend<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        bounds: Option<SupportBounds>,
    ) -> ScriptResult<bool> {
        let friend_region = match bounds {
            Some(bounds) => bounds.region.clip(&fgo.locations.support.friend_region)?,
            None => fgo.locations.support.friend_region,
        };

        let marks = [
            fgo.images.get(Images::Friend, None)?,
            fgo.images.get(Images::Guest, None)?,
            fgo.images.get(Images::Follow, None)?,
        ];
        for mark in &marks {
            if fgo.api.contains(friend_region, mark)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
