use std::time::Duration;

use crate::automata_error::AutomataResult;
use crate::clock::{Clock, Sleep};
use crate::kotlin_duration::to_delay_millis;
use crate::script_abort_exception::ScriptAbortException;
use crate::shared::{Shared, borrow, borrow_mut};

pub trait ScriptControl {
    fn is_exit_requested(&self) -> bool;

    fn is_paused(&self) -> bool;

    fn wait_while_paused(&mut self) -> AutomataResult<()>;
}

pub struct ExitManager<'a> {
    control: Shared<'a, dyn ScriptControl + 'a>,
    clock: Shared<'a, dyn Clock + 'a>,
}

impl<'a> ExitManager<'a> {
    pub fn new(
        control: Shared<'a, dyn ScriptControl + 'a>,
        clock: Shared<'a, dyn Clock + 'a>,
    ) -> Self {
        Self { control, clock }
    }

    pub fn wait(&self, duration: Duration) -> AutomataResult<()> {
        self.check_exit_requested()?;

        let millis = to_delay_millis(duration);
        if millis == 0 {
            return Ok(());
        }
        let slept = borrow_mut(self.clock, "clock")?.sleep(Duration::from_millis(millis))?;
        match slept {
            Sleep::Elapsed => Ok(()),
            Sleep::ExitRequested => Err(ScriptAbortException.into()),
        }
    }

    pub fn check_exit_requested(&self) -> AutomataResult<()> {
        let (exit_requested, paused) = {
            let control = borrow(self.control, "script control")?;
            (control.is_exit_requested(), control.is_paused())
        };
        if !exit_requested && !paused {
            return Ok(());
        }

        if exit_requested {
            return Err(ScriptAbortException.into());
        }
        loop {
            borrow_mut(self.control, "script control")?.wait_while_paused()?;
            let control = borrow(self.control, "script control")?;
            if control.is_exit_requested() {
                return Err(ScriptAbortException.into());
            }
            if !control.is_paused() {
                return Ok(());
            }
        }
    }
}
