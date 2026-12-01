use std::time::Duration;

use super::support_screen::SupportScreen;
use super::unsupported_settings::SupportedConfig;
use crate::enums::support_class::SupportClass;
use crate::prefs::support_preferences::SupportPreferences;
use crate::script_error::ScriptResult;

#[derive(Clone, Copy)]
pub struct SupportClassPicker<'a> {
    screen: &'a dyn SupportScreen,
    support_prefs: &'a SupportPreferences,
}

impl<'a> SupportClassPicker<'a> {
    pub fn new(screen: &'a dyn SupportScreen, supported: SupportedConfig<'a>) -> Self {
        Self {
            screen,
            support_prefs: &supported.config().support,
        }
    }

    pub(crate) fn is_for(
        &self,
        screen: &dyn SupportScreen,
        supported: SupportedConfig<'_>,
    ) -> bool {
        std::ptr::addr_eq(self.screen, screen)
            && std::ptr::eq(self.support_prefs, &supported.config().support)
    }

    pub fn select_support_class(&self) -> ScriptResult<()> {
        self.select(self.support_prefs.support_class)
    }

    pub fn select(&self, support_class: SupportClass) -> ScriptResult<()> {
        if support_class == SupportClass::None {
            return Ok(());
        }

        self.screen.click(support_class)?;

        self.screen.delay(Duration::from_millis(500))
    }

    pub fn should_also_check_all(&self) -> bool {
        self.support_prefs.also_check_all && self.support_prefs.support_class.can_also_check_all()
    }
}
