use std::time::Duration;

use crate::automata_error::AutomataResult;
use crate::exit_manager::ExitManager;
use crate::highlight_color::HighlightColor;
use crate::platform_impl::PlatformImpl;
use crate::region::Region;
use crate::shared::{Shared, borrow, borrow_mut};
use crate::transformer::Transformer;

pub const DEFAULT_DURATION: Duration = Duration::from_millis(300);

pub trait Highlighter {
    fn invoke(
        &self,
        region: Region,
        color: HighlightColor,
        duration: Duration,
    ) -> AutomataResult<()>;
}

pub struct RealHighlighter<'a, P> {
    exit_manager: &'a ExitManager<'a>,
    platform_impl: Shared<'a, dyn PlatformImpl<P> + 'a>,
    transform: &'a dyn Transformer,
}

impl<'a, P> RealHighlighter<'a, P> {
    pub fn new(
        exit_manager: &'a ExitManager<'a>,
        platform_impl: Shared<'a, dyn PlatformImpl<P> + 'a>,
        transform: &'a dyn Transformer,
    ) -> Self {
        Self {
            exit_manager,
            platform_impl,
            transform,
        }
    }
}

impl<P> Highlighter for RealHighlighter<'_, P> {
    fn invoke(
        &self,
        region: Region,
        color: HighlightColor,
        duration: Duration,
    ) -> AutomataResult<()> {
        self.exit_manager.check_exit_requested()?;
        let debug_mode = borrow(self.platform_impl, "platform")?.prefs().debug_mode();
        if debug_mode {
            let screen = self.transform.to_screen_region(region)?;
            borrow_mut(self.platform_impl, "platform")?.highlight(screen, duration, color)?;
        }
        Ok(())
    }
}
