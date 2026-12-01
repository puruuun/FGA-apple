use std::time::Duration;

use automata::AutomataApi;

use crate::fgo_automata_api::FgoAutomataApi;
use crate::modules::party_selection::PartySelection;
use crate::modules::quest_items::QuestItems;
use crate::script_error::ScriptResult;

#[derive(Debug, PartialEq, Eq)]
pub struct QuestLaunch {
    party_selection: PartySelection,
    items: QuestItems,
}

impl QuestLaunch {
    pub fn new(party: i32, items: QuestItems) -> Self {
        Self {
            party_selection: PartySelection::new(party),
            items,
        }
    }

    pub fn items(&self) -> &QuestItems {
        &self.items
    }

    pub fn select_party<A: AutomataApi>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<()> {
        self.party_selection.select_party(fgo)
    }

    pub fn start<A: AutomataApi>(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<()> {
        let tuning = self.items.tuning().quest;
        self.party_selection.select_party(fgo)?;
        fgo.api.wait(tuning.delay(Duration::from_secs(1))?, true)?;
        self.items.prepare(fgo)?;
        fgo.api.wait(tuning.delay(Duration::from_secs(1))?, true)?;
        fgo.api.click(fgo.locations.menu_start_quest_click, 1)?;
        fgo.api.wait(tuning.delay(Duration::from_secs(2))?, true)?;
        Ok(())
    }
}
