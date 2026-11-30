use std::rc::Rc;
use std::time::Duration;

use automata::Clock;

use super::command_position::CommandPosition;
use super::run_state::RunState;
use crate::models::enemy_target::EnemyTarget;

pub struct BattleState<P> {
    clock: Rc<dyn Clock>,
    timestamp: Duration,
    max_time_per_run: Duration,
    min_time_per_run: Option<Duration>,
    average_time_per_run: Duration,
    total_turns: i32,
    max_turns_per_run: i32,
    min_turns_per_run: i32,
    average_turns_per_run: f64,
    runs: i32,
    run_state: RunState<P>,
    pub command_position: Option<CommandPosition>,
    pub hakuno_shuffled_this_turn: bool,
}

impl<P> BattleState<P> {
    pub fn new(clock: Rc<dyn Clock>) -> Self {
        let now = clock.now();
        Self {
            clock,
            timestamp: now,
            max_time_per_run: Duration::ZERO,
            min_time_per_run: None,
            average_time_per_run: Duration::ZERO,
            total_turns: 0,
            max_turns_per_run: 0,
            min_turns_per_run: i32::MAX,
            average_turns_per_run: 0.0,
            runs: 0,
            run_state: RunState::new(now),
            command_position: None,
            hakuno_shuffled_this_turn: false,
        }
    }

    pub fn mark_start_time(&mut self) {
        self.timestamp = self.clock.now();
    }

    pub fn total_battle_time(&self) -> Duration {
        self.clock.now().saturating_sub(self.timestamp)
    }

    pub fn max_time_per_run(&self) -> Duration {
        self.max_time_per_run
    }

    pub fn min_time_per_run(&self) -> Option<Duration> {
        self.min_time_per_run
    }

    pub fn average_time_per_run(&self) -> Duration {
        self.average_time_per_run
    }

    pub fn max_turns_per_run(&self) -> i32 {
        self.max_turns_per_run
    }

    pub fn min_turns_per_run(&self) -> i32 {
        self.min_turns_per_run
    }

    pub fn average_turns_per_run(&self) -> f64 {
        self.average_turns_per_run
    }

    pub fn runs(&self) -> i32 {
        self.runs
    }

    fn set_runs(&mut self, value: i32) {
        self.runs = value;

        let now = self.clock.now();
        let run_time = self.run_state.run_time(now);

        self.max_time_per_run = run_time.max(self.max_time_per_run);
        self.min_time_per_run = Some(match self.min_time_per_run {
            Some(min) => run_time.min(min),
            None => run_time,
        });
        let runs = u128::try_from(self.runs).unwrap_or(1).max(1);
        self.average_time_per_run = Duration::from_nanos(
            u64::try_from(self.total_battle_time().as_nanos() / runs).unwrap_or(u64::MAX),
        );

        let run_turns = self.run_state.total_turns();
        self.total_turns = self.total_turns.wrapping_add(run_turns);
        self.max_turns_per_run = self.max_turns_per_run.max(run_turns);
        self.min_turns_per_run = self.min_turns_per_run.min(run_turns);
        self.average_turns_per_run = f64::from(self.total_turns) / f64::from(self.runs);

        self.run_state = RunState::new(now);
    }

    pub fn chosen_target(&self) -> Option<EnemyTarget> {
        self.run_state.stage_state().chosen_target
    }

    pub fn set_chosen_target(&mut self, value: Option<EnemyTarget>) {
        self.run_state.stage_state_mut().chosen_target = value;
    }

    pub fn stage_count_snapshot(&self) -> Option<&P> {
        self.run_state.stage_state().stage_count_snapshot.as_ref()
    }

    pub fn set_stage_count_snapshot(&mut self, value: Option<P>) {
        self.run_state.stage_state_mut().stage_count_snapshot = value;
    }

    pub fn shuffled(&self) -> bool {
        self.run_state.shuffled
    }

    pub fn set_shuffled(&mut self, value: bool) {
        self.run_state.shuffled = value;
    }

    pub fn stage(&self) -> i32 {
        self.run_state.stage()
    }

    pub fn turn(&self) -> i32 {
        self.run_state.turn()
    }

    pub fn run_total_turns(&self) -> i32 {
        self.run_state.total_turns()
    }

    pub fn command_stage(&self) -> i32 {
        self.command_position
            .map_or_else(|| self.stage(), |position| position.stage)
    }

    pub fn command_turn(&self) -> i32 {
        self.command_position
            .map_or_else(|| self.turn(), |position| position.turn)
    }

    pub fn command_total_turn(&self) -> i32 {
        self.command_position
            .map_or(0, |position| position.total_turn)
    }

    pub fn next_turn(&mut self) {
        self.hakuno_shuffled_this_turn = false;
        self.run_state.next_turn();
    }

    pub fn next_stage(&mut self) -> i32 {
        self.run_state.next_stage()
    }

    pub fn abandon_run(&mut self) {
        self.run_state.stage_state_mut().stage_count_snapshot = None;
        self.run_state = RunState::new(self.clock.now());
        self.hakuno_shuffled_this_turn = false;
        self.command_position = None;
    }

    pub fn next_run(&mut self) -> i32 {
        self.hakuno_shuffled_this_turn = false;
        self.command_position = None;
        self.set_runs(self.runs.wrapping_add(1));
        self.runs
    }
}
