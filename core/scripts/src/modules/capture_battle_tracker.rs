use automata::AutomataApi;

use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::ScriptLog;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaptureBattleTracker {
    started: bool,
}

impl CaptureBattleTracker {
    pub fn new() -> Self {
        Self { started: false }
    }

    pub fn enabled(&self) -> bool {
        false
    }

    pub fn start<A: AutomataApi>(&mut self, fgo: &FgoAutomataApi<'_, A>) {
        if self.started {
            return;
        }
        self.started = true;
        fgo.messages.log(ScriptLog::CaptureMode(self.enabled()));
    }
}
