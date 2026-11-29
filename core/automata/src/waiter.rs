use std::time::Duration;

use crate::automata_error::AutomataResult;
use crate::exit_manager::ExitManager;
use crate::kotlin_duration::times;
use crate::platform_impl::PlatformImpl;
use crate::shared::{Shared, borrow};

pub trait Waiter {
    fn invoke(&self, duration: Duration, apply_multiplier: bool) -> AutomataResult<()>;
}

pub struct RealWaiter<'a, P> {
    platform_impl: Shared<'a, dyn PlatformImpl<P> + 'a>,
    exit_manager: &'a ExitManager<'a>,
}

impl<'a, P> RealWaiter<'a, P> {
    pub fn new(
        platform_impl: Shared<'a, dyn PlatformImpl<P> + 'a>,
        exit_manager: &'a ExitManager<'a>,
    ) -> Self {
        Self {
            platform_impl,
            exit_manager,
        }
    }
}

impl<P> Waiter for RealWaiter<'_, P> {
    fn invoke(&self, duration: Duration, apply_multiplier: bool) -> AutomataResult<()> {
        let multiplier = if apply_multiplier {
            borrow(self.platform_impl, "platform")?
                .prefs()
                .wait_multiplier()
        } else {
            1.0
        };
        self.exit_manager.wait(times(duration, multiplier)?)
    }
}
