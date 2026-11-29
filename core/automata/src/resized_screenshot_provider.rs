use std::cell::{Cell, RefCell};

use crate::automata_error::AutomataResult;
use crate::pattern::Pattern;
use crate::platform_impl::PlatformImpl;
use crate::screenshot_service::{Screenshot, ScreenshotService};
use crate::shared::{borrow, borrow_mut};

pub struct ResizedScreenshotProvider<'a, P> {
    original: &'a dyn ScreenshotService<P>,
    scale: Cell<f64>,
    resize_target: RefCell<P>,
}

impl<'a, P: Pattern> ResizedScreenshotProvider<'a, P> {
    pub fn new(
        original: &'a dyn ScreenshotService<P>,
        scale: f64,
        platform_impl: &dyn PlatformImpl<P>,
    ) -> AutomataResult<Self> {
        Ok(Self {
            original,
            scale: Cell::new(scale),
            resize_target: RefCell::new(platform_impl.get_resizable_blank_pattern()?),
        })
    }

    pub fn resize(&self, scale: f64) {
        self.scale.set(scale);
    }

    pub fn take_full_display_screenshot(&self) -> AutomataResult<P> {
        self.original.take_screenshot()?.copy()
    }
}

impl<P: Pattern> ScreenshotService<P> for ResizedScreenshotProvider<'_, P> {
    fn take_screenshot(&self) -> AutomataResult<Screenshot<'_, P>> {
        let shot = self.original.take_screenshot()?;
        shot.resize_into(
            &mut *borrow_mut(&self.resize_target, "resize target")?,
            (shot.size()? * self.scale.get())?,
        )?;
        Ok(Screenshot::Shared(borrow(
            &self.resize_target,
            "resize target",
        )?))
    }
}
