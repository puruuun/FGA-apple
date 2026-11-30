use automata::AutomataApi;

use crate::enums::support_selection_mode_enum::SupportSelectionModeEnum;
use crate::support_selection::first_support_selection::FirstSupportSelection;
use crate::support_selection::manual_support_selection::ManualSupportSelection;
use crate::support_selection::preferred_support_selection::PreferredSupportSelection;
use crate::support_selection::support_selection_provider::SupportSelectionProvider;

pub struct SupportModeDecider<'a, A: AutomataApi> {
    first_support_selection: FirstSupportSelection<'a, A>,
    preferred_support_selection: PreferredSupportSelection<'a, A>,
    manual_support_selection: ManualSupportSelection,
}

impl<'a, A: AutomataApi> SupportModeDecider<'a, A> {
    pub fn new(
        first_support_selection: FirstSupportSelection<'a, A>,
        preferred_support_selection: PreferredSupportSelection<'a, A>,
    ) -> Self {
        Self {
            first_support_selection,
            preferred_support_selection,
            manual_support_selection: ManualSupportSelection,
        }
    }

    pub fn decide(
        &mut self,
        selection_mode: SupportSelectionModeEnum,
    ) -> &mut dyn SupportSelectionProvider {
        match selection_mode {
            SupportSelectionModeEnum::First => &mut self.first_support_selection,
            SupportSelectionModeEnum::Manual => &mut self.manual_support_selection,
            SupportSelectionModeEnum::Preferred => &mut self.preferred_support_selection,
        }
    }
}
