use crate::automata_error::AutomataResult;

pub trait ScreenshotService<P> {
    fn take_screenshot(&mut self) -> AutomataResult<&P>;
}
