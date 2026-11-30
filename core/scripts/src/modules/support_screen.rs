use std::time::Duration;

use automata::{AutomataApi, Swiper};

use super::support::SUPPORT_REGION_TOOL_SIMILARITY;
use crate::enums::support_class::SupportClass;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::script_error::ScriptResult;

pub trait SupportScreen {
    fn scroll_down(&self) -> ScriptResult<()>;
    fn scroll_to_top(&self) -> ScriptResult<()>;
    fn click(&self, support_class: SupportClass) -> ScriptResult<()>;
    fn delay(&self, duration: Duration) -> ScriptResult<()>;
    fn refresh(&self) -> ScriptResult<()>;
    fn refresh_available(&self) -> ScriptResult<bool>;
    fn is_any_dialog_open(&self) -> ScriptResult<bool>;
    fn no_supports_present(&self) -> ScriptResult<bool>;
    fn some_supports_present(&self) -> ScriptResult<bool>;
    fn is_list_loaded(&self) -> ScriptResult<bool>;
}

pub struct RealSupportScreen<'a, A: AutomataApi> {
    fgo: &'a FgoAutomataApi<'a, A>,
    swipe: &'a dyn Swiper,
}

impl<'a, A: AutomataApi> RealSupportScreen<'a, A> {
    pub fn new(fgo: &'a FgoAutomataApi<'a, A>, swipe: &'a dyn Swiper) -> Self {
        Self { fgo, swipe }
    }
}

impl<A: AutomataApi> SupportScreen for RealSupportScreen<'_, A> {
    fn scroll_down(&self) -> ScriptResult<()> {
        let support = &self.fgo.locations.support;
        self.swipe
            .invoke(support.list_swipe_start, support.list_swipe_end)?;
        Ok(())
    }

    fn scroll_to_top(&self) -> ScriptResult<()> {
        self.fgo
            .api
            .click(self.fgo.locations.support.list_top_click, 1)?;
        Ok(())
    }

    fn click(&self, support_class: SupportClass) -> ScriptResult<()> {
        self.fgo
            .api
            .click(self.fgo.locations.support.locate(support_class), 1)?;
        Ok(())
    }

    fn delay(&self, duration: Duration) -> ScriptResult<()> {
        self.fgo.api.wait(duration, false)?;
        Ok(())
    }

    fn refresh(&self) -> ScriptResult<()> {
        self.fgo
            .api
            .click(self.fgo.locations.support.update_click, 1)?;
        self.fgo.api.wait(Duration::from_secs(1), true)?;

        self.fgo
            .api
            .click(self.fgo.locations.support.update_yes_click, 1)?;
        Ok(())
    }

    fn refresh_available(&self) -> ScriptResult<bool> {
        let image = self.fgo.images.get(Images::SupportRefresh, None)?;
        Ok(self
            .fgo
            .api
            .contains(self.fgo.locations.support.refresh_region, &image)?)
    }

    fn is_any_dialog_open(&self) -> ScriptResult<bool> {
        let image = self.fgo.images.get(Images::SupportExtra, None)?;
        Ok(!self
            .fgo
            .api
            .contains(self.fgo.locations.support.extra_region, &image)?)
    }

    fn no_supports_present(&self) -> ScriptResult<bool> {
        Ok(self.fgo.find_image(
            self.fgo.locations.support.not_found_region,
            Images::SupportNotFound,
        )?)
    }

    fn some_supports_present(&self) -> ScriptResult<bool> {
        let support = &self.fgo.locations.support;
        let button = self
            .fgo
            .images
            .get(Images::SupportConfirmSetupButton, None)?;
        if self.fgo.api.exists(
            support.confirm_setup_button_region,
            &button,
            Duration::ZERO,
            Some(SUPPORT_REGION_TOOL_SIMILARITY),
        )? {
            return Ok(true);
        }
        let guest = self.fgo.images.get(Images::Guest, None)?;
        Ok(self.fgo.api.contains(support.friend_region, &guest)?)
    }

    fn is_list_loaded(&self) -> ScriptResult<bool> {
        self.fgo.api.use_same_snap_in(|| -> ScriptResult<bool> {
            Ok(self.no_supports_present()? || self.some_supports_present()?)
        })
    }
}
