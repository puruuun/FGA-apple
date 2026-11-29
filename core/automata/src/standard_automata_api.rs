use std::time::Duration;

use crate::automata_api::AutomataApi;
use crate::automata_error::{AutomataError, AutomataResult};
use crate::clicker::Clicker;
use crate::color_manager::ColorManager;
use crate::highlight_color::HighlightColor;
use crate::highlighter::{DEFAULT_DURATION, Highlighter};
use crate::image_matcher::ImageMatcher;
use crate::location::Location;
use crate::r#match::Match;
use crate::ocr_service::OcrService;
use crate::pattern::Pattern;
use crate::region::Region;
use crate::screenshot_manager::ScreenshotManager;
use crate::shared::{Shared, borrow_mut};
use crate::transformer::Transformer;
use crate::waiter::Waiter;

pub struct StandardAutomataApi<'a, P> {
    screenshot_manager: &'a ScreenshotManager<'a, P>,
    highlight: &'a dyn Highlighter,
    click: &'a dyn Clicker,
    image_matcher: &'a dyn ImageMatcher<P>,
    transform: &'a dyn Transformer,
    color_manager: &'a ColorManager,
    wait: &'a dyn Waiter,
    ocr_service: Shared<'a, dyn OcrService<P> + 'a>,
}

impl<'a, P: Pattern> StandardAutomataApi<'a, P> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        screenshot_manager: &'a ScreenshotManager<'a, P>,
        highlight: &'a dyn Highlighter,
        click: &'a dyn Clicker,
        image_matcher: &'a dyn ImageMatcher<P>,
        transform: &'a dyn Transformer,
        color_manager: &'a ColorManager,
        wait: &'a dyn Waiter,
        ocr_service: Shared<'a, dyn OcrService<P> + 'a>,
    ) -> Self {
        Self {
            screenshot_manager,
            highlight,
            click,
            image_matcher,
            transform,
            color_manager,
            wait,
            ocr_service,
        }
    }

    fn crop_screenshot(&self, region: Region) -> AutomataResult<P> {
        let screenshot = self.screenshot_manager.get_screenshot()?;
        screenshot.crop(self.transform.to_image(region)?)
    }
}

impl<P: Pattern> AutomataApi for StandardAutomataApi<'_, P> {
    type Pattern = P;

    fn get_pattern(&self, region: Region, tag: &str) -> AutomataResult<P> {
        let cropped = self.crop_screenshot(region)?;
        self.highlight
            .invoke(region, HighlightColor::Info, DEFAULT_DURATION)?;
        let mut copy = cropped.copy()?;
        copy.set_tag(tag);
        Ok(copy)
    }

    fn use_same_snap_in<T, E: From<AutomataError>>(
        &self,
        block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.screenshot_manager.use_same_snap_in(block)
    }

    fn use_color<T, E: From<AutomataError>>(
        &self,
        block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.color_manager.use_color(block)
    }

    fn wait(&self, duration: Duration, apply_multiplier: bool) -> AutomataResult<()> {
        self.wait.invoke(duration, apply_multiplier)
    }

    fn click(&self, location: Location, times: i32) -> AutomataResult<()> {
        self.click.invoke(location, times)
    }

    fn exists(
        &self,
        region: Region,
        image: &P,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        self.image_matcher
            .exists(region, image, timeout, similarity)
    }

    fn wait_vanish(
        &self,
        region: Region,
        image: &P,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        self.image_matcher
            .wait_vanish(region, image, timeout, similarity)
    }

    fn find_all(
        &self,
        region: Region,
        pattern: &P,
        similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>> {
        self.image_matcher.find_all(region, pattern, similarity)
    }

    fn is_white(&self, region: Region) -> AutomataResult<bool> {
        self.image_matcher.is_white(region)
    }

    fn is_black(&self, region: Region) -> AutomataResult<bool> {
        self.image_matcher.is_black(region)
    }

    fn detect_text(&self, region: Region, outlined_text: bool) -> AutomataResult<String> {
        let thresholded = self.crop_screenshot(region)?.threshold(0.5)?;
        let text = if outlined_text {
            thresholded.fill_text()?
        } else {
            thresholded
        };
        self.highlight
            .invoke(region, HighlightColor::Info, DEFAULT_DURATION)?;
        borrow_mut(self.ocr_service, "ocr service")?.detect_text(&text)
    }

    fn exists_map(
        &self,
        items: &[(&P, Region)],
        timeout: Duration,
        similarity: Option<f64>,
        require_all: bool,
    ) -> AutomataResult<bool> {
        self.image_matcher
            .exists_map(items, timeout, similarity, require_all)
    }
}
