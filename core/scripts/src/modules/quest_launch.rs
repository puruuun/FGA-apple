use std::time::Duration;

use automata::AutomataApi;

use crate::fgo_automata_api::FgoAutomataApi;
use crate::modules::party_selection::PartySelection;
use crate::prefs::i_added_feature_tuning::FeatureTuning;
use crate::script_error::ScriptResult;

#[derive(Debug, PartialEq, Eq)]
pub struct QuestLaunch {
    party_selection: PartySelection,
    tuning: FeatureTuning,
}

impl QuestLaunch {
    pub fn new(party: i32, tuning: FeatureTuning) -> Self {
        Self {
            party_selection: PartySelection::new(party),
            tuning,
        }
    }

    pub fn select_party<A: AutomataApi>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<()> {
        self.party_selection.select_party(fgo)
    }

    pub fn start<A: AutomataApi>(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<()> {
        self.party_selection.select_party(fgo)?;
        fgo.api
            .wait(self.tuning.delay(Duration::from_secs(1))?, true)?;
        fgo.api
            .wait(self.tuning.delay(Duration::from_secs(1))?, true)?;
        fgo.api.click(fgo.locations.menu_start_quest_click, 1)?;
        fgo.api
            .wait(self.tuning.delay(Duration::from_secs(2))?, true)?;
        Ok(())
    }
}
