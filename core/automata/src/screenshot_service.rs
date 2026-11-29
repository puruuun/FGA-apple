use std::cell::Ref;
use std::ops::Deref;

use crate::automata_error::AutomataResult;

pub enum Screenshot<'s, P> {
    Owned(P),
    Shared(Ref<'s, P>),
}

impl<P> Deref for Screenshot<'_, P> {
    type Target = P;

    fn deref(&self) -> &P {
        match self {
            Screenshot::Owned(pattern) => pattern,
            Screenshot::Shared(pattern) => pattern,
        }
    }
}

pub trait ScreenshotService<P> {
    fn take_screenshot(&self) -> AutomataResult<Screenshot<'_, P>>;
}
