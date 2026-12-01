use crate::modules::unsupported_settings::SupportedConfig;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use automata::{AutomataApi, Clock};

use super::connection_retry::ConnectionRetry;
use super::support_class_picker::SupportClassPicker;
use super::support_screen::SupportScreen;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::ScriptNotify;
use crate::script_error::ScriptResult;

const SUPPORT_REFRESH_THRESHOLD: Duration = Duration::from_secs(10);

pub struct SupportScreenRefresher<'a, A: AutomataApi> {
    fgo: &'a FgoAutomataApi<'a, A>,
    screen: &'a dyn SupportScreen,
    connection_retry: ConnectionRetry,
    support_class_picker: SupportClassPicker<'a>,
    clock: Rc<dyn Clock>,
    last_support_refresh_timestamp: Cell<Option<Duration>>,
}

impl<'a, A: AutomataApi> SupportScreenRefresher<'a, A> {
    pub fn new(
        fgo: &'a FgoAutomataApi<'a, A>,
        screen: &'a dyn SupportScreen,
        connection_retry: ConnectionRetry,
        support_class_picker: SupportClassPicker<'a>,
        clock: Rc<dyn Clock>,
    ) -> Self {
        Self {
            fgo,
            screen,
            connection_retry,
            support_class_picker,
            clock,
            last_support_refresh_timestamp: Cell::new(None),
        }
    }

    pub(crate) fn is_for(
        &self,
        screen: &dyn SupportScreen,
        supported: SupportedConfig<'_>,
    ) -> bool {
        std::ptr::addr_eq(self.screen, screen)
            && self.support_class_picker.is_for(screen, supported)
    }

    pub fn refresh_support_list(&self) -> ScriptResult<()> {
        let refresh_available = self.screen.refresh_available()?;
        if refresh_available {
            self.screen.refresh()?;
        } else {
            self.perform_refresh()?;
        }

        self.wait_for_support_screen_to_load()
    }

    fn perform_refresh(&self) -> ScriptResult<()> {
        if let Some(mark) = self.last_support_refresh_timestamp.get() {
            let elapsed = self.clock.now().saturating_sub(mark);
            if let Some(to_wait) = SUPPORT_REFRESH_THRESHOLD.checked_sub(elapsed)
                && !to_wait.is_zero()
            {
                self.fgo
                    .messages
                    .notify(ScriptNotify::SupportListUpdatingIn(to_wait));

                self.screen.delay(to_wait)?;
            }
        }

        self.screen.refresh()
    }

    fn update_last_support_refresh_timestamp(&self) {
        self.last_support_refresh_timestamp
            .set(Some(self.clock.now()));
    }

    fn poll_till_list_loads(&self) -> ScriptResult<()> {
        loop {
            if self.connection_retry.needs_to_retry(self.fgo)? {
                self.connection_retry.retry(self.fgo)?;
            } else if self.screen.is_any_dialog_open()? {
                self.screen.delay(Duration::from_secs(1))?;
            } else if self.screen.is_list_loaded()? {
                return Ok(());
            }

            self.screen.delay(Duration::from_millis(100))?;
        }
    }

    fn wait_till_list_loads(&self) -> ScriptResult<()> {
        let result = self.poll_till_list_loads();
        self.update_last_support_refresh_timestamp();
        result
    }

    pub fn wait_for_support_screen_to_load(&self) -> ScriptResult<()> {
        self.wait_till_list_loads()?;
        self.support_class_picker.select_support_class()
    }
}
