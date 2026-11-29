use crate::automata_error::AutomataResult;
use crate::pattern::Pattern;
use crate::platform_impl::PlatformImpl;
use crate::screenshot_service::ScreenshotService;

pub struct ResizedScreenshotProvider<'a, P> {
    original: Box<dyn ScreenshotService<P> + 'a>,
    scale: f64,
    resize_target: P,
}

impl<'a, P: Pattern> ResizedScreenshotProvider<'a, P> {
    pub fn new(
        original: Box<dyn ScreenshotService<P> + 'a>,
        scale: f64,
        platform_impl: &dyn PlatformImpl<P>,
    ) -> AutomataResult<Self> {
        Ok(Self {
            original,
            scale,
            resize_target: platform_impl.get_resizable_blank_pattern()?,
        })
    }

    pub fn resize(&mut self, scale: f64) {
        self.scale = scale;
    }

    pub fn take_full_display_screenshot(&mut self) -> AutomataResult<P> {
        self.original.take_screenshot()?.copy()
    }
}

impl<P: Pattern> ScreenshotService<P> for ResizedScreenshotProvider<'_, P> {
    fn take_screenshot(&mut self) -> AutomataResult<&P> {
        let shot = self.original.take_screenshot()?;
        shot.resize_into(&mut self.resize_target, (shot.size()? * self.scale)?)?;
        Ok(&self.resize_target)
    }
}
