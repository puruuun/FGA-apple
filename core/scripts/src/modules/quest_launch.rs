use std::time::Duration;

use automata::AutomataApi;

use crate::fgo_automata_api::FgoAutomataApi;
use crate::modules::party_selection::PartySelection;
use crate::modules::quest_items::QuestItems;
use crate::prefs::i_added_feature_tuning::FeatureTuning;
use crate::script_error::ScriptResult;

#[derive(Debug, PartialEq, Eq)]
pub struct QuestLaunch {
    party_selection: PartySelection,
    items: QuestItems,
    tuning: FeatureTuning,
}

impl QuestLaunch {
    pub fn new(party_selection: PartySelection, items: QuestItems, tuning: FeatureTuning) -> Self {
        Self {
            party_selection,
            items,
            tuning,
        }
    }

    pub fn items(&self) -> &QuestItems {
        &self.items
    }

    pub fn party_selection_mut(&mut self) -> &mut PartySelection {
        &mut self.party_selection
    }

    pub fn start<A: AutomataApi>(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<()> {
        self.party_selection.select_party(fgo)?;
        fgo.api
            .wait(self.tuning.delay(Duration::from_secs(1))?, true)?;
        self.items.prepare(fgo)?;
        fgo.api
            .wait(self.tuning.delay(Duration::from_secs(1))?, true)?;
        fgo.api.click(fgo.locations.menu_start_quest_click, 1)?;
        fgo.api
            .wait(self.tuning.delay(Duration::from_secs(2))?, true)?;
        Ok(())
    }
}
