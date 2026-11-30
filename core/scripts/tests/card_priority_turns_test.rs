#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use scripts::models::card_priority_per_wave::CardPriorityPerWave;

const ENTRY0: &str = "WB, WA, WQ, B, A, Q, RB, RA, RQ";
const ENTRY1: &str = "Q, WQ, RQ, A, WA, RA, B, WB, RB";
const ENTRY2: &str = "RA, WA, A, B, WB, RB, Q, WQ, RQ";

#[test]
fn ten_entries_parse_and_are_stored_unchanged() {
    let text: Vec<&str> = (0..10)
        .map(|index| {
            if index == 9 {
                ENTRY2
            } else if index % 2 == 0 {
                ENTRY0
            } else {
                ENTRY1
            }
        })
        .collect();
    let text = text.join("\n");

    let parsed = CardPriorityPerWave::of(&text).unwrap();

    assert_eq!(parsed.len(), 10);
    assert_eq!(
        CardPriorityPerWave::of(&parsed.to_string())
            .unwrap()
            .to_string(),
        parsed.to_string()
    );
    assert_eq!(parsed.to_string().lines().count(), 10);
    let expected = CardPriorityPerWave::of(ENTRY2).unwrap().at_wave(0).unwrap();
    let last: Vec<String> = parsed
        .at_wave(9)
        .unwrap()
        .iter()
        .take(9)
        .map(ToString::to_string)
        .collect();
    let expected: Vec<String> = expected.iter().take(9).map(ToString::to_string).collect();
    assert_eq!(last.join(", "), expected.join(", "));
}

#[test]
fn the_last_entry_repeats_past_the_end_of_the_list() {
    let three = [ENTRY0, ENTRY1, ENTRY2].join("\n");
    let parsed = CardPriorityPerWave::of(&three).unwrap();

    assert_eq!(parsed.at_wave(2).unwrap(), parsed.at_wave(3).unwrap());
    assert_eq!(parsed.at_wave(2).unwrap(), parsed.at_wave(50).unwrap());
}

#[path = "common/battle.rs"]
mod battle;
#[path = "common/clock.rs"]
mod clock;

mod command_position {
    use super::{battle, clock};
    use scripts::enums::command_start_mode::CommandStartMode;
    use scripts::models::battle::battle_state::BattleState;
    use scripts::modules::command_start_gate::CommandStartGate;

    fn gate(mode: CommandStartMode) -> CommandStartGate {
        let mut config = battle::battle_config(battle::test_execution_profile());
        config.command_start_mode = mode;
        config.command_start_servant = 1;
        config.command_start_card_count = 2;
        config.command_start_max_turns = 0;
        config.secondary_start_enabled = false;
        CommandStartGate::new(&config).unwrap()
    }

    #[test]
    fn run_turn_counter_keeps_counting_across_waves() {
        let mut state: BattleState<()> = BattleState::new(clock::clock());
        let mut seen = Vec::new();

        state.next_stage();
        state.next_turn();
        seen.push(state.run_total_turns());
        state.next_turn();
        seen.push(state.run_total_turns());
        state.next_stage();
        state.next_turn();
        seen.push(state.run_total_turns());

        assert_eq!(seen, vec![1, 2, 3]);
        assert_eq!(state.turn(), 0);
    }

    #[test]
    fn basic_mode_starts_at_entry_zero_on_the_first_turn() {
        let gate = gate(CommandStartMode::Basic);

        assert_eq!(gate.position(0, 0, 1).total_turn, 0);
        assert_eq!(gate.position(0, 1, 2).total_turn, 1);
        assert_eq!(gate.position(1, 0, 3).total_turn, 2);
    }

    #[test]
    fn turns_waiting_for_the_card_count_start_use_the_first_entry() {
        let mut state: BattleState<()> = BattleState::new(clock::clock());
        state.next_stage();
        state.next_turn();
        state.next_turn();

        assert_eq!(state.command_total_turn(), 0);
    }
}
