use std::time::Duration;

use automata::{AutomataApi, Clock, Location};

use crate::script_error::ScriptResult;

pub const MIN_SECONDS: i32 = 1;
pub const MAX_SECONDS: i32 = 60;
pub const DEFAULT_SECONDS: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissionPopupClear {
    location: Location,
}

impl MissionPopupClear {
    pub fn new(location: Location) -> Self {
        Self { location }
    }

    pub fn clamp_seconds(raw: i32) -> i32 {
        raw.clamp(MIN_SECONDS, MAX_SECONDS)
    }

    pub fn clear<A: AutomataApi>(
        &self,
        api: &A,
        clock: &dyn Clock,
        duration: Duration,
    ) -> ScriptResult<()> {
        let start = clock.now();
        loop {
            api.click(self.location, 10)?;
            if clock.now().saturating_sub(start) >= duration {
                return Ok(());
            }
        }
    }
}
