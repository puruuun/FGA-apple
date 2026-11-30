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

#[path = "common/fakes.rs"]
mod fakes;

mod clicking {
    use super::{ENTRY0, ENTRY1, ENTRY2, battle, fakes};
    use fakes::{FakeCaster, World};
    use scripts::enums::brave_chain_enum::BraveChainEnum;
    use scripts::enums::card_priority_split::CardPrioritySplit;
    use scripts::models::battle::battle_state::BattleState;
    use scripts::models::battle::command_position::CommandPosition;
    use scripts::models::card_priority_per_wave::CardPriorityPerWave;
    use scripts::models::command_card::CommandCard;
    use scripts::models::command_card::Face::{self, A, B, C, D, E};
    use scripts::models::field_slot::FieldSlot;
    use scripts::models::np_usage::NPUsage;
    use scripts::models::team_slot::TeamSlot;
    use scripts::modules::battle_execution::BattleExecution;
    use scripts::prefs::execution_profile::ExecutionProfile;

    fn face0() -> Vec<CommandCard> {
        faces(&[A, E, B])
    }

    fn face1() -> Vec<CommandCard> {
        faces(&[B, E, C])
    }

    fn face2() -> Vec<CommandCard> {
        faces(&[C, D, A])
    }

    fn faces(list: &[Face]) -> Vec<CommandCard> {
        list.iter().map(|f| CommandCard::Face(*f)).collect()
    }

    fn three() -> String {
        [ENTRY0, ENTRY1, ENTRY2].join("\n")
    }

    struct Fixture {
        world: World,
        execution: BattleExecution,
        state: BattleState<automata::VisionPattern>,
    }

    impl Fixture {
        fn new(
            priority: &str,
            split: CardPrioritySplit,
            rearrange: Vec<bool>,
            brave_chains: Vec<BraveChainEnum>,
        ) -> Fixture {
            let profile = ExecutionProfile {
                card_priority: CardPriorityPerWave::of(priority),
                card_priority_split: split,
                rearrange_cards: rearrange,
                brave_chains,
                use_servant_priority: false,
                use_servant_priorities: Vec::new(),
                card_priority_styles: Vec::new(),
                ..battle::test_execution_profile()
            };
            let mut state = fakes::state();
            state.next_stage();
            Fixture {
                world: World::basic(),
                execution: BattleExecution::new(&battle::battle_config(profile)).unwrap(),
                state,
            }
        }

        fn click(&mut self, stage: i32, turn: i32, total_turn: i32) -> Vec<CommandCard> {
            let caster = FakeCaster::new();
            self.state.command_position = Some(CommandPosition::new(stage, turn, total_turn));
            fakes::click_cards(
                &self.world,
                &self.execution,
                &fakes::deployed(&[(FieldSlot::A, TeamSlot::A)]),
                &self.state,
                &caster,
                &battle::lineup1(),
                &NPUsage::none(),
                false,
            )
            .unwrap();
            caster.taps()
        }
    }

    #[test]
    fn wave_mode_follows_the_wave_and_ignores_the_turn_count() {
        let mut f = Fixture::new(&three(), CardPrioritySplit::Wave, Vec::new(), Vec::new());

        assert_eq!(f.click(0, 0, 0), face0());
        assert_eq!(f.click(0, 1, 1), face0());
        assert_eq!(f.click(1, 0, 2), face1());
        assert_eq!(f.click(2, 0, 3), face2());
        assert_eq!(f.click(9, 0, 9), face2());
    }

    #[test]
    fn turn_mode_follows_the_cumulative_turn_across_a_wave_change() {
        let mut f = Fixture::new(&three(), CardPrioritySplit::Turn, Vec::new(), Vec::new());

        assert_eq!(f.click(0, 0, 0), face0());
        assert_eq!(f.click(0, 1, 1), face1());
        assert_eq!(f.click(1, 0, 2), face2());
    }

    #[test]
    fn turn_mode_repeats_the_last_entry() {
        let mut f = Fixture::new(&three(), CardPrioritySplit::Turn, Vec::new(), Vec::new());

        assert_eq!(f.click(2, 4, 7), face2());
    }

    #[test]
    fn rearrange_and_brave_chains_follow_the_turn_entry() {
        let mut f = Fixture::new(
            &three(),
            CardPrioritySplit::Turn,
            vec![false, false, true],
            Vec::new(),
        );

        assert_eq!(f.click(0, 0, 0), face0());
        assert_eq!(f.click(0, 2, 2), faces(&[C, A, D]));
    }

    #[test]
    fn rearrange_stays_on_the_wave_entry_in_wave_mode() {
        let mut f = Fixture::new(
            &three(),
            CardPrioritySplit::Wave,
            vec![false, false, true],
            Vec::new(),
        );

        assert_eq!(f.click(0, 2, 2), face0());
    }
}
