use std::time::Duration;

use automata::AutomataApi;

use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::ScriptLog;
use crate::images::Images;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartySelection {
    party: i32,
    party_selected: bool,
}

impl PartySelection {
    pub fn new(party: i32) -> Self {
        Self {
            party,
            party_selected: false,
        }
    }

    pub fn select_party<A: AutomataApi>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<()> {
        let party = self.party;
        let array = &fgo.locations.party_selection_array;
        let Some(index) = usize::try_from(party).ok().filter(|i| *i < array.len()) else {
            return Ok(());
        };
        if self.party_selected {
            return Ok(());
        }
        let image = fgo.images.get(Images::SelectedParty, None)?;
        let current_party = fgo
            .api
            .find(fgo.locations.selected_party_region, &image, None)?
            .and_then(|found| {
                let center = found.region.center().x;
                let mut nearest: Option<(usize, i32)> = None;
                for (i, location) in array.iter().enumerate() {
                    let distance = (location.x - center).abs();
                    if nearest.is_none_or(|(_, d)| distance < d) {
                        nearest = Some((i, distance));
                    }
                }
                nearest.and_then(|(i, _)| i32::try_from(i).ok())
            });

        fgo.messages.log(ScriptLog::CurrentParty(current_party));

        if current_party.is_none() {
            let temp_party = if party == 0 { 1 } else { 0 };
            fgo.api.click(array[temp_party], 1)?;

            fgo.api.wait(Duration::from_secs(1), true)?;
        }

        if current_party != Some(party) {
            fgo.api.click(array[index], 1)?;

            fgo.api.wait(Duration::from_millis(1200), true)?;
        }

        self.party_selected = true;
        Ok(())
    }
}
