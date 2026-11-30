use std::time::Duration;

use automata::AutomataApi;

use super::support_class_picker::SupportClassPicker;
use super::support_screen::SupportScreen;
use super::support_screen_refresher::SupportScreenRefresher;
use crate::enums::support_class::SupportClass;
use crate::prefs::support_preferences_common::SupportPreferencesCommon;
use crate::script_error::ScriptResult;
use crate::support_selection::support_selection_provider::SupportSelectionProvider;
use crate::support_selection::support_selection_result::SupportSelectionResult;

pub struct SupportSelectionLoop<'r, 'a, A: AutomataApi> {
    screen: &'a dyn SupportScreen,
    common_support_prefs: SupportPreferencesCommon,
    refresher: &'r SupportScreenRefresher<'a, A>,
    support_class_picker: SupportClassPicker<'a>,
}

impl<'r, 'a, A: AutomataApi> SupportSelectionLoop<'r, 'a, A> {
    pub fn new(
        screen: &'a dyn SupportScreen,
        common_support_prefs: SupportPreferencesCommon,
        refresher: &'r SupportScreenRefresher<'a, A>,
        support_class_picker: SupportClassPicker<'a>,
    ) -> Self {
        Self {
            screen,
            common_support_prefs,
            refresher,
            support_class_picker,
        }
    }

    pub fn select(&self, provider: &mut dyn SupportSelectionProvider) -> ScriptResult<bool> {
        let mut number_of_swipes = 0;
        let mut number_of_updates = 0;
        let mut on_all_list = false;
        let also_check_all = self.support_class_picker.should_also_check_all();
        self.refresher.wait_for_support_screen_to_load()?;
        self.screen.delay(Duration::from_millis(500))?;

        let mut result: Option<SupportSelectionResult> = None;
        loop {
            let current = if matches!(result, None | Some(SupportSelectionResult::Refresh))
                && self.screen.no_supports_present()?
            {
                SupportSelectionResult::Refresh
            } else {
                provider.select()?
            };
            result = Some(current);

            if current == SupportSelectionResult::Done {
                return Ok(true);
            } else if current == SupportSelectionResult::ScrollDown
                && number_of_swipes < self.common_support_prefs.swipes_per_update
            {
                self.screen.scroll_down()?;

                number_of_swipes += 1;
                self.screen.delay(Duration::from_millis(300))?;
            } else if also_check_all && !on_all_list {
                self.support_class_picker.select(SupportClass::All)?;
                on_all_list = true;
                number_of_swipes = 0;
                result = None;
            } else if current == SupportSelectionResult::EarlyRefresh
                || number_of_updates < self.common_support_prefs.max_updates
            {
                self.refresher.refresh_support_list()?;
                on_all_list = false;

                number_of_updates += 1;
                number_of_swipes = 0;
            } else {
                self.screen.scroll_to_top()?;
                return Ok(false);
            }
        }
    }
}
