use automata::AutomataApi;

use super::support_class_picker::SupportClassPicker;
use super::support_mode_decider::SupportModeDecider;
use super::support_screen::SupportScreen;
use super::support_screen_refresher::SupportScreenRefresher;
use super::support_selection_loop::SupportSelectionLoop;
use super::unsupported_settings::SupportedConfig;
use crate::enums::support_selection_mode_enum::SupportSelectionModeEnum;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::prefs::support_preferences::SupportPreferences;
use crate::script_error::ScriptResult;
use crate::support_selection::first_support_selection::FirstSupportSelection;
use crate::support_selection::manual_support_selection::ManualSupportSelection;
use crate::support_selection::preferred_support_selection::PreferredSupportSelection;
use crate::support_selection::support_selection_provider::SupportSelectionProvider;

pub const SUPPORT_REGION_TOOL_SIMILARITY: f64 = 0.75;

pub struct Support<'a, A: AutomataApi> {
    decider: SupportModeDecider<'a, A>,
    selection_loop: SupportSelectionLoop<'a, 'a, A>,
    support_prefs: &'a SupportPreferences,
}

impl<'a, A: AutomataApi> Support<'a, A> {
    pub fn new(
        fgo: &'a FgoAutomataApi<'a, A>,
        supported: SupportedConfig<'a>,
        screen: &'a dyn SupportScreen,
        refresher: &'a SupportScreenRefresher<'a, A>,
    ) -> Self {
        let picker = SupportClassPicker::new(screen, supported);
        Self {
            decider: SupportModeDecider::new(
                FirstSupportSelection::new(fgo),
                PreferredSupportSelection::new(fgo, supported),
            ),
            selection_loop: SupportSelectionLoop::new(
                screen,
                fgo.prefs.support(),
                refresher,
                picker,
            ),
            support_prefs: &supported.config().support,
        }
    }

    pub fn select_support(&mut self) -> ScriptResult<()> {
        self.select_support_in(self.support_prefs.selection_mode)
    }

    pub fn select_support_in(
        &mut self,
        selection_mode: SupportSelectionModeEnum,
    ) -> ScriptResult<()> {
        let provider = self.decider.decide(selection_mode);

        if !self.selection_loop.select(provider)? {
            let fallback = self.decider.decide(self.support_prefs.fallback_to);

            if !self.selection_loop.select(fallback)? {
                ManualSupportSelection.select()?;
            }
        }
        Ok(())
    }
}
