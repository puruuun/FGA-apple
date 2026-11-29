use std::time::Duration;

use crate::automata_error::AutomataResult;
use crate::clock::{Clock, Sleep};
use crate::kotlin_duration::to_delay_millis;
use crate::script_abort_exception::ScriptAbortException;

pub trait ScriptControl {
    fn is_exit_requested(&self) -> bool;

    fn is_paused(&self) -> bool;

    fn wait_while_paused(&self) -> AutomataResult<()>;
}

pub struct ExitManager<'a> {
    control: &'a dyn ScriptControl,
    clock: &'a dyn Clock,
}

impl<'a> ExitManager<'a> {
    pub fn new(control: &'a dyn ScriptControl, clock: &'a dyn Clock) -> Self {
        Self { control, clock }
    }

    pub fn wait(&self, duration: Duration) -> AutomataResult<()> {
        self.check_exit_requested()?;

        let millis = to_delay_millis(duration);
        if millis == 0 {
            return Ok(());
        }
        let slept = self.clock.sleep(Duration::from_millis(millis))?;
        match slept {
            Sleep::Elapsed => Ok(()),
            Sleep::ExitRequested => Err(ScriptAbortException.into()),
        }
    }

    pub fn check_exit_requested(&self) -> AutomataResult<()> {
        let (exit_requested, paused) = {
            let control = self.control;
            (control.is_exit_requested(), control.is_paused())
        };
        if !exit_requested && !paused {
            return Ok(());
        }

        if exit_requested {
            return Err(ScriptAbortException.into());
        }
        loop {
            self.control.wait_while_paused()?;
            let control = self.control;
            if control.is_exit_requested() {
                return Err(ScriptAbortException.into());
            }
            if !control.is_paused() {
                return Ok(());
            }
        }
    }
}
