use std::time::Duration;

use super::stage_state::StageState;
use super::turn_state::TurnState;

pub struct RunState<P> {
    timestamp: Duration,
    total_turns: i32,
    stage: i32,
    stage_state: StageState<P>,
    turn: i32,
    turn_state: TurnState,
    pub shuffled: bool,
}

impl<P> RunState<P> {
    pub fn new(now: Duration) -> Self {
        Self {
            timestamp: now,
            total_turns: 0,
            stage: -1,
            stage_state: StageState::new(),
            turn: -1,
            turn_state: TurnState,
            shuffled: false,
        }
    }

    pub fn run_time(&self, now: Duration) -> Duration {
        now.saturating_sub(self.timestamp)
    }

    pub fn total_turns(&self) -> i32 {
        self.total_turns
    }

    pub fn stage(&self) -> i32 {
        self.stage
    }

    fn set_stage(&mut self, value: i32) {
        self.stage = value;
        self.stage_state = StageState::new();
        self.set_turn(-1);
    }

    pub fn stage_state(&self) -> &StageState<P> {
        &self.stage_state
    }

    pub fn stage_state_mut(&mut self) -> &mut StageState<P> {
        &mut self.stage_state
    }

    pub fn turn(&self) -> i32 {
        self.turn
    }

    fn set_turn(&mut self, value: i32) {
        self.turn = value;

        if value != -1 {
            self.total_turns = self.total_turns.wrapping_add(1);
        }

        self.turn_state = TurnState;
    }

    pub fn turn_state(&self) -> &TurnState {
        &self.turn_state
    }

    pub fn next_stage(&mut self) -> i32 {
        self.set_stage(self.stage.wrapping_add(1));
        self.stage
    }

    pub fn next_turn(&mut self) -> i32 {
        self.set_turn(self.turn.wrapping_add(1));
        self.turn
    }
}
