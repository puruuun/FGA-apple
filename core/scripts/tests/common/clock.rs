#![allow(dead_code)]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use automata::{AutomataResult, Clock, Sleep};

#[derive(Default)]
pub struct FixedClock {
    now: Cell<Duration>,
}

impl FixedClock {
    pub fn advance(&self, by: Duration) {
        self.now.set(self.now.get() + by);
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Duration {
        self.now.get()
    }

    fn sleep(&self, duration: Duration) -> AutomataResult<Sleep> {
        self.advance(duration);
        Ok(Sleep::Elapsed)
    }
}

pub fn clock() -> Rc<FixedClock> {
    Rc::new(FixedClock::default())
}
