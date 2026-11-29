use crate::automata_error::AutomataResult;
use crate::exit_manager::ExitManager;
use crate::gesture_service::GestureService;
use crate::location::Location;
use crate::shared::{Shared, borrow_mut};
use crate::transformer::Transformer;

pub trait Clicker {
    fn invoke(&self, location: Location, times: i32) -> AutomataResult<()>;
}

pub struct RealClicker<'a> {
    gesture_service: Shared<'a, dyn GestureService + 'a>,
    exit_manager: &'a ExitManager<'a>,
    transform: &'a dyn Transformer,
}

impl<'a> RealClicker<'a> {
    pub fn new(
        gesture_service: Shared<'a, dyn GestureService + 'a>,
        exit_manager: &'a ExitManager<'a>,
        transform: &'a dyn Transformer,
    ) -> Self {
        Self {
            gesture_service,
            exit_manager,
            transform,
        }
    }
}

impl Clicker for RealClicker<'_> {
    fn invoke(&self, location: Location, times: i32) -> AutomataResult<()> {
        self.exit_manager.check_exit_requested()?;
        let screen = self.transform.to_screen_location(location)?;
        borrow_mut(self.gesture_service, "gesture service")?.click(screen, times)
    }
}
