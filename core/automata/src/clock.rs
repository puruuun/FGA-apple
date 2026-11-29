use std::time::Duration;

use crate::automata_error::AutomataResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sleep {
    Elapsed,
    ExitRequested,
}

pub trait Clock {
    fn now(&self) -> Duration;

    fn sleep(&mut self, duration: Duration) -> AutomataResult<Sleep>;
}
