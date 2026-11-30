#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;
#[path = "common/clock.rs"]
mod clock;

use scripts::enums::command_start_mode::CommandStartMode;
use scripts::models::battle::battle_state::BattleState;
use scripts::models::battle::command_position::CommandPosition;
use scripts::modules::command_start_gate::CommandStartGate;

fn gate(mode: CommandStartMode) -> CommandStartGate {
    let mut config = battle::battle_config(battle::test_execution_profile());
    config.command_start_mode = mode;
    config.command_start_servant = 1;
    config.command_start_card_count = 2;
    config.command_start_max_turns = 0;
    config.secondary_start_enabled = false;
    config.tertiary_start_enabled = false;
    CommandStartGate::new(&config).unwrap()
}

#[test]
fn basic_mode_has_no_gate_or_offsets() {
    let gate = gate(CommandStartMode::Basic);
    assert!(!gate.is_waiting());
    assert_eq!(gate.position(2, 4, 0), CommandPosition::at(2, 4));
}

#[test]
fn actual_turn_statistics_stay_independent_of_command_turns() {
    let mut state: BattleState<()> = BattleState::new(clock::clock());
    state.next_stage();
    for _ in 0..3 {
        state.next_turn();
    }
    state.command_position = Some(CommandPosition::at(0, 0));
    assert_eq!(state.turn(), 2);
    assert_eq!(state.command_turn(), 0);
    state.next_run();
    assert_eq!(state.min_turns_per_run(), 3);
    assert_eq!(state.command_position, None);
}
