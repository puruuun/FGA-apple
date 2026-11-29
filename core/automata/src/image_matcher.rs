use std::time::Duration;

use crate::automata_error::{AutomataError, AutomataResult};
use crate::clock::Clock;
use crate::exit_manager::ExitManager;
use crate::highlight_color::HighlightColor;
use crate::highlighter::{DEFAULT_DURATION, Highlighter};
use crate::r#match::Match;
use crate::pattern::Pattern;
use crate::platform_impl::PlatformImpl;
use crate::region::Region;
use crate::screenshot_manager::ScreenshotManager;
use crate::shared::{Shared, borrow};
use crate::transformer::Transformer;
use crate::waiter::Waiter;

pub const SCAN_INTERVAL: Duration = Duration::from_millis(330);

pub trait ImageMatcher<P> {
    fn exists(
        &self,
        region: Region,
        image: &P,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool>;

    fn wait_vanish(
        &self,
        region: Region,
        image: &P,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool>;

    fn find_all(
        &self,
        region: Region,
        pattern: &P,
        similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>>;

    fn is_white(&self, region: Region) -> AutomataResult<bool>;

    fn is_black(&self, region: Region) -> AutomataResult<bool>;

    fn exists_map(
        &self,
        items: &[(&P, Region)],
        timeout: Duration,
        similarity: Option<f64>,
        require_all: bool,
    ) -> AutomataResult<bool>;
}

pub struct RealImageMatcher<'a, P> {
    exit_manager: &'a ExitManager<'a>,
    screenshot_manager: &'a ScreenshotManager<'a, P>,
    platform_impl: Shared<'a, dyn PlatformImpl<P> + 'a>,
    wait: &'a dyn Waiter,
    highlight: &'a dyn Highlighter,
    transform: &'a dyn Transformer,
    clock: Shared<'a, dyn Clock + 'a>,
}

impl<'a, P: Pattern> RealImageMatcher<'a, P> {
    pub fn new(
        exit_manager: &'a ExitManager<'a>,
        screenshot_manager: &'a ScreenshotManager<'a, P>,
        platform_impl: Shared<'a, dyn PlatformImpl<P> + 'a>,
        wait: &'a dyn Waiter,
        highlight: &'a dyn Highlighter,
        transform: &'a dyn Transformer,
        clock: Shared<'a, dyn Clock + 'a>,
    ) -> Self {
        Self {
            exit_manager,
            screenshot_manager,
            platform_impl,
            wait,
            highlight,
            transform,
            clock,
        }
    }

    fn mark_now(&self) -> AutomataResult<Duration> {
        Ok(borrow(self.clock, "clock")?.now())
    }

    fn exists_now(
        &self,
        region: Region,
        image: &P,
        similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        Ok(!self.find_all(region, image, similarity)?.is_empty())
    }

    fn check_condition_loop(
        &self,
        condition: &mut dyn FnMut() -> AutomataResult<bool>,
        timeout: Duration,
    ) -> AutomataResult<bool> {
        let end_time_mark = self.mark_now()?.saturating_add(timeout);

        loop {
            let scan_start = self.mark_now()?;

            if condition()? {
                return Ok(true);
            }

            if self.mark_now()? >= end_time_mark {
                break;
            }

            let elapsed = self.mark_now()?.saturating_sub(scan_start);
            let time_to_wait = SCAN_INTERVAL.checked_sub(elapsed);

            if let Some(time_to_wait) = time_to_wait.filter(|d| !d.is_zero()) {
                self.wait.invoke(time_to_wait, true)?;
            }
        }

        Ok(false)
    }

    fn crop_screenshot(&self, region: Region) -> AutomataResult<P> {
        let screenshot = self.screenshot_manager.get_screenshot()?;
        screenshot.crop(self.transform.to_image(region)?)
    }

    fn highlight_result(&self, region: Region, found: bool) -> AutomataResult<()> {
        let color = if found {
            HighlightColor::Success
        } else {
            HighlightColor::Error
        };
        self.highlight.invoke(region, color, DEFAULT_DURATION)
    }
}

impl<P: Pattern> ImageMatcher<P> for RealImageMatcher<'_, P> {
    fn exists(
        &self,
        region: Region,
        image: &P,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        self.exit_manager.check_exit_requested()?;
        self.check_condition_loop(&mut || self.exists_now(region, image, similarity), timeout)
    }

    fn wait_vanish(
        &self,
        region: Region,
        image: &P,
        timeout: Duration,
        similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        self.exit_manager.check_exit_requested()?;
        self.check_condition_loop(
            &mut || Ok(!self.exists_now(region, image, similarity)?),
            timeout,
        )
    }

    fn find_all(
        &self,
        region: Region,
        pattern: &P,
        similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>> {
        let matches = {
            let cropped = self.crop_screenshot(region)?;
            let similarity = match similarity {
                Some(similarity) => similarity,
                None => borrow(self.platform_impl, "platform")?
                    .prefs()
                    .min_similarity(),
            };
            let mut matches = Vec::new();
            for found in cropped.find_matches(pattern, similarity)? {
                let found = found?;
                self.exit_manager.check_exit_requested()?;

                let matched_region =
                    self.transform.image_to_script(found.region)? + region.location();

                matches.push(Match::new(matched_region, found.score));
            }
            matches
        };

        self.highlight_result(region, !matches.is_empty())?;

        Ok(matches)
    }

    fn is_white(&self, region: Region) -> AutomataResult<bool> {
        let white = self.crop_screenshot(region)?.is_white()?;
        self.highlight_result(region, white)?;
        Ok(white)
    }

    fn is_black(&self, region: Region) -> AutomataResult<bool> {
        let black = self.crop_screenshot(region)?.is_black()?;
        self.highlight_result(region, black)?;
        Ok(black)
    }

    fn exists_map(
        &self,
        items: &[(&P, Region)],
        timeout: Duration,
        similarity: Option<f64>,
        require_all: bool,
    ) -> AutomataResult<bool> {
        self.exit_manager.check_exit_requested()?;
        let image_check = || -> AutomataResult<bool> {
            if require_all {
                for &(image, region) in items {
                    if !self.exists_now(region, image, similarity)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            } else {
                for &(image, region) in items {
                    if self.exists_now(region, image, similarity)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        };
        self.check_condition_loop(
            &mut || {
                if !self.screenshot_manager.use_previous_snap() {
                    self.screenshot_manager
                        .use_same_snap_in::<bool, AutomataError>(image_check)
                } else {
                    image_check()
                }
            },
            timeout,
        )
    }
}
