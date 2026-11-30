#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use scripts::enums::card_priority_style::CardPriorityStyle::{Affinity, Servant};
use scripts::models::per_entry_settings as per_entry;

#[test]
fn blank_stored_text_is_an_empty_list_so_the_old_values_apply() {
    assert!(per_entry::parse_styles("").is_empty());
    assert!(per_entry::parse_flags("  ").is_empty());
    assert_eq!(
        per_entry::with_legacy(&per_entry::parse_styles(""), Servant),
        vec![Servant]
    );
    assert_eq!(
        per_entry::with_legacy(&per_entry::parse_flags(""), true),
        vec![true]
    );
}

#[test]
fn stored_text_round_trips_and_tolerates_bad_entries() {
    let styles = vec![Affinity, Servant, Servant];
    assert_eq!(
        per_entry::serialize_styles(&styles),
        "Affinity,Servant,Servant"
    );
    assert_eq!(per_entry::parse_styles("Affinity,Servant,Servant"), styles);
    assert_eq!(
        per_entry::parse_styles("Servant,Nonsense"),
        vec![Servant, Affinity]
    );

    let flags = vec![true, false];
    assert_eq!(per_entry::serialize_flags(&flags), "true,false");
    assert_eq!(per_entry::parse_flags("true,false"), flags);
}

#[path = "common/battle.rs"]
mod battle;

mod entries {
    use super::battle;
    use scripts::enums::brave_chain_enum::BraveChainEnum;
    use scripts::enums::card_affinity_enum::CardAffinityEnum;
    use scripts::enums::card_priority_split::CardPrioritySplit;
    use scripts::enums::card_priority_style::CardPriorityStyle::{self, Affinity, Servant};
    use scripts::enums::card_type_enum::CardTypeEnum;
    use scripts::models::card_priority_per_wave::CardPriorityPerWave;
    use scripts::models::command_card::Face::{self, A, B, C, D, E};
    use scripts::models::field_slot::FieldSlot;
    use scripts::models::parsed_card::ParsedCard;
    use scripts::models::servant_card_priority_per_wave::ServantCardPriorityPerWave;
    use scripts::models::servant_priority_per_wave::ServantPriorityPerWave;
    use scripts::models::team_slot::TeamSlot;
    use scripts::modules::battle_execution::{BattleExecution, Profile};
    use scripts::modules::face_card_priority::FaceCardPriority;
    use scripts::prefs::execution_profile::ExecutionProfile;

    fn card(face: Face, slot: FieldSlot, r#type: CardTypeEnum) -> ParsedCard {
        let servant = match slot {
            FieldSlot::A => TeamSlot::A,
            FieldSlot::B => TeamSlot::B,
            FieldSlot::C => TeamSlot::C,
        };
        ParsedCard {
            affinity: CardAffinityEnum::Normal,
            ..ParsedCard::new(face, servant, Some(slot), r#type)
        }
    }

    fn hand() -> Vec<ParsedCard> {
        vec![
            card(A, FieldSlot::A, CardTypeEnum::Buster),
            card(B, FieldSlot::B, CardTypeEnum::Arts),
            card(C, FieldSlot::A, CardTypeEnum::Arts),
            card(D, FieldSlot::C, CardTypeEnum::Quick),
            card(E, FieldSlot::B, CardTypeEnum::Buster),
        ]
    }

    const AFFINITY_LIST: &str = "B, A, Q, WB, WA, WQ, RB, RA, RQ";
    const SERVANT_LIST: &str = "2B,2A,2Q,1B,1A,1Q,3B,3A,3Q";

    fn affinity_order() -> Vec<Face> {
        vec![A, E, B, C, D]
    }

    fn servant_order() -> Vec<Face> {
        vec![E, B, A, C, D]
    }

    fn servant_priority_order() -> Vec<Face> {
        vec![D, E, B, A, C]
    }

    fn entries(n: usize, text: &str) -> String {
        vec![text; n].join("\n")
    }

    struct P {
        styles: Vec<CardPriorityStyle>,
        flags: Vec<bool>,
        entry_count: usize,
        split: CardPrioritySplit,
        rearrange: Vec<bool>,
        brave_chains: Vec<BraveChainEnum>,
        legacy_style: CardPriorityStyle,
        legacy_flag: bool,
    }

    impl Default for P {
        fn default() -> Self {
            P {
                styles: Vec::new(),
                flags: Vec::new(),
                entry_count: 2,
                split: CardPrioritySplit::Wave,
                rearrange: Vec::new(),
                brave_chains: Vec::new(),
                legacy_style: Affinity,
                legacy_flag: false,
            }
        }
    }

    fn profile(p: P) -> ExecutionProfile {
        ExecutionProfile {
            skill_command: String::new(),
            card_priority: CardPriorityPerWave::of(&entries(p.entry_count, AFFINITY_LIST)),
            card_priority_split: p.split,
            card_priority_style: p.legacy_style,
            card_priority_styles: p.styles,
            servant_card_priority: ServantCardPriorityPerWave::of(&entries(
                p.entry_count,
                SERVANT_LIST,
            ))
            .unwrap(),
            use_servant_priority: p.legacy_flag,
            use_servant_priorities: p.flags,
            servant_priority: ServantPriorityPerWave::of(&entries(p.entry_count, "3,2,1,4,5,6"))
                .unwrap(),
            brave_chains: p.brave_chains,
            rearrange_cards: p.rearrange,
        }
    }

    fn active(p: P) -> Profile {
        BattleExecution::new(&battle::battle_config(profile(p)))
            .unwrap()
            .active()
            .clone()
    }

    fn sorted(priority: &FaceCardPriority, entry: i32) -> Vec<Face> {
        battle::faces(&priority.sort(&hand(), entry).unwrap())
    }

    #[test]
    fn brave_chains_are_skipped_only_on_servant_entries() {
        let chains = vec![
            BraveChainEnum::WithNP,
            BraveChainEnum::WithNP,
            BraveChainEnum::Avoid,
        ];
        let active = active(P {
            styles: vec![Affinity, Servant, Affinity],
            entry_count: 3,
            brave_chains: chains,
            rearrange: vec![true, true, false],
            ..P::default()
        });

        assert_eq!(active.brave_chain_at(0), BraveChainEnum::WithNP);
        assert_eq!(active.brave_chain_at(1), BraveChainEnum::None);
        assert_eq!(active.brave_chain_at(2), BraveChainEnum::Avoid);
        assert!(active.rearrange_at(0));
        assert!(!active.rearrange_at(1));
        assert!(!active.rearrange_at(2));
    }

    #[test]
    fn the_last_entry_repeats_for_style_and_servant_priority() {
        let flagged = FaceCardPriority::new(
            CardPriorityPerWave::of(AFFINITY_LIST).unwrap(),
            ServantPriorityPerWave::of("3,2,1,4,5,6").unwrap(),
            vec![Affinity],
            vec![false, true],
            ServantCardPriorityPerWave::default(),
        );
        assert_eq!(sorted(&flagged, 0), affinity_order());
        assert_eq!(sorted(&flagged, 1), servant_priority_order());
        assert_eq!(sorted(&flagged, 9), servant_priority_order());
    }

    #[test]
    fn empty_per_entry_prefs_fall_back_to_the_old_single_values_for_every_entry() {
        let legacy_servant = active(P {
            legacy_style: Servant,
            entry_count: 3,
            ..P::default()
        });
        for entry in 0..=5 {
            assert_eq!(legacy_servant.style_at(entry), Servant);
        }
        assert_eq!(sorted(&legacy_servant.priority, 2), servant_order());

        let legacy_flag = active(P {
            legacy_flag: true,
            entry_count: 3,
            ..P::default()
        });
        for entry in 0..=5 {
            assert!(legacy_flag.priority.use_servant_priority_at(entry));
            assert_eq!(
                sorted(&legacy_flag.priority, entry),
                servant_priority_order()
            );
        }

        let legacy_off = active(P::default());
        assert_eq!(sorted(&legacy_off.priority, 1), affinity_order());
    }

    #[test]
    fn stored_per_entry_values_win_over_the_old_single_values() {
        let active = active(P {
            styles: vec![Affinity],
            flags: vec![false],
            legacy_style: Servant,
            legacy_flag: true,
            ..P::default()
        });

        assert_eq!(active.style_at(3), Affinity);
        assert!(!active.priority.use_servant_priority_at(3));
    }
}

#[path = "common/fakes.rs"]
mod fakes;

mod clicking {
    use super::{battle, fakes};
    use fakes::{FakeCaster, World};
    use scripts::enums::card_affinity_enum::CardAffinityEnum;
    use scripts::enums::card_priority_split::CardPrioritySplit;
    use scripts::enums::card_priority_style::CardPriorityStyle::{self, Affinity, Servant};
    use scripts::enums::card_type_enum::CardTypeEnum;
    use scripts::models::auto_skill_action::Atk;
    use scripts::models::battle::battle_state::BattleState;
    use scripts::models::battle::command_position::CommandPosition;
    use scripts::models::card_priority_per_wave::CardPriorityPerWave;
    use scripts::models::command_card::CommandCard;
    use scripts::models::command_card::Face::{self, A, B, C, D, E};
    use scripts::models::direct_card_sequence::DirectCardSequence;
    use scripts::models::field_slot::FieldSlot;
    use scripts::models::np_usage::NPUsage;
    use scripts::models::parsed_card::ParsedCard;
    use scripts::models::servant_card_priority_per_wave::ServantCardPriorityPerWave;
    use scripts::models::servant_priority_per_wave::ServantPriorityPerWave;
    use scripts::models::team_slot::TeamSlot;
    use scripts::modules::battle_execution::BattleExecution;
    use scripts::prefs::execution_profile::ExecutionProfile;

    fn card(face: Face, slot: FieldSlot, r#type: CardTypeEnum) -> ParsedCard {
        let servant = match slot {
            FieldSlot::A => TeamSlot::A,
            FieldSlot::B => TeamSlot::B,
            FieldSlot::C => TeamSlot::C,
        };
        ParsedCard {
            affinity: CardAffinityEnum::Normal,
            ..ParsedCard::new(face, servant, Some(slot), r#type)
        }
    }

    fn hand() -> Vec<ParsedCard> {
        vec![
            card(A, FieldSlot::A, CardTypeEnum::Buster),
            card(B, FieldSlot::B, CardTypeEnum::Arts),
            card(C, FieldSlot::A, CardTypeEnum::Arts),
            card(D, FieldSlot::C, CardTypeEnum::Quick),
            card(E, FieldSlot::B, CardTypeEnum::Buster),
        ]
    }

    const AFFINITY_LIST: &str = "B, A, Q, WB, WA, WQ, RB, RA, RQ";
    const SERVANT_LIST: &str = "2B,2A,2Q,1B,1A,1Q,3B,3A,3Q";

    fn faces(list: &[Face]) -> Vec<CommandCard> {
        list.iter().map(|f| CommandCard::Face(*f)).collect()
    }

    fn affinity_order() -> Vec<CommandCard> {
        faces(&[A, E, B])
    }

    fn servant_order() -> Vec<CommandCard> {
        faces(&[E, B, A])
    }

    fn servant_priority_order() -> Vec<CommandCard> {
        faces(&[D, E, B])
    }

    fn entries(n: usize, text: &str) -> String {
        vec![text; n].join("\n")
    }

    struct P {
        styles: Vec<CardPriorityStyle>,
        flags: Vec<bool>,
        entry_count: usize,
        split: CardPrioritySplit,
        rearrange: Vec<bool>,
    }

    impl Default for P {
        fn default() -> Self {
            P {
                styles: Vec::new(),
                flags: Vec::new(),
                entry_count: 2,
                split: CardPrioritySplit::Wave,
                rearrange: Vec::new(),
            }
        }
    }

    fn profile(p: P) -> ExecutionProfile {
        ExecutionProfile {
            skill_command: String::new(),
            card_priority: CardPriorityPerWave::of(&entries(p.entry_count, AFFINITY_LIST)),
            card_priority_split: p.split,
            card_priority_style: Affinity,
            card_priority_styles: p.styles,
            servant_card_priority: ServantCardPriorityPerWave::of(&entries(
                p.entry_count,
                SERVANT_LIST,
            ))
            .unwrap(),
            use_servant_priority: false,
            use_servant_priorities: p.flags,
            servant_priority: ServantPriorityPerWave::of(&entries(p.entry_count, "3,2,1,4,5,6"))
                .unwrap(),
            brave_chains: Vec::new(),
            rearrange_cards: p.rearrange,
        }
    }

    struct Clicker {
        world: World,
        execution: BattleExecution,
        state: BattleState<automata::VisionPattern>,
    }

    impl Clicker {
        fn new(profile: ExecutionProfile) -> Clicker {
            let mut state = fakes::state();
            state.next_stage();
            Clicker {
                world: World::basic(),
                execution: BattleExecution::new(&battle::battle_config(profile)).unwrap(),
                state,
            }
        }

        fn click_with(&mut self, stage: i32, total_turn: i32, usage: &NPUsage) -> Vec<CommandCard> {
            let caster = FakeCaster::new();
            self.state.command_position = Some(CommandPosition::new(stage, 0, total_turn));
            fakes::click_cards(
                &self.world,
                &self.execution,
                &fakes::deployed(&[
                    (FieldSlot::A, TeamSlot::A),
                    (FieldSlot::B, TeamSlot::B),
                    (FieldSlot::C, TeamSlot::C),
                ]),
                &self.state,
                &caster,
                &hand(),
                usage,
                false,
            )
            .unwrap();
            caster.taps()
        }

        fn click(&mut self, stage: i32, total_turn: i32) -> Vec<CommandCard> {
            self.click_with(stage, total_turn, &NPUsage::none())
        }
    }

    fn clicker(p: P) -> Clicker {
        Clicker::new(profile(p))
    }

    #[test]
    fn mixed_styles_pick_differently_per_wave() {
        let mut c = clicker(P {
            styles: vec![Affinity, Servant],
            ..P::default()
        });

        assert_eq!(c.click(0, 0), affinity_order());
        assert_eq!(c.click(1, 0), servant_order());
    }

    #[test]
    fn servant_priority_applies_only_to_the_entries_whose_switch_is_on() {
        let mut c = clicker(P {
            flags: vec![true, false],
            ..P::default()
        });

        assert_eq!(c.click(0, 0), servant_priority_order());
        assert_eq!(c.click(1, 0), affinity_order());
    }

    #[test]
    fn servant_priority_switch_is_ignored_on_a_servant_style_entry() {
        let mut c = clicker(P {
            styles: vec![Servant, Affinity],
            flags: vec![true, true],
            ..P::default()
        });

        assert_eq!(c.click(0, 0), servant_order());
        assert_eq!(c.click(1, 0), servant_priority_order());
    }

    #[test]
    fn rearrange_is_applied_on_affinity_entries_and_skipped_only_on_servant_entries() {
        let mut c = clicker(P {
            styles: vec![Affinity, Servant, Affinity],
            entry_count: 3,
            rearrange: vec![true, true, true],
            ..P::default()
        });

        assert_eq!(c.click(0, 0), faces(&[A, B, E]));
        assert_eq!(c.click(1, 0), servant_order());
        assert_eq!(c.click(2, 0), faces(&[A, B, E]));
    }

    #[test]
    fn turn_split_selects_the_style_by_the_run_turn() {
        let mut c = clicker(P {
            styles: vec![Affinity, Servant],
            split: CardPrioritySplit::Turn,
            ..P::default()
        });

        assert_eq!(c.click(0, 0), affinity_order());
        assert_eq!(c.click(0, 1), servant_order());
        assert_eq!(c.click(0, 7), servant_order());
    }

    #[test]
    fn the_last_entry_repeats_for_style_and_servant_priority_clicking_half() {
        let mut styled = clicker(P {
            styles: vec![Affinity, Servant],
            entry_count: 2,
            ..P::default()
        });
        assert_eq!(styled.click(5, 0), servant_order());
    }

    #[test]
    fn direct_cards_unselected_fallback_follows_the_style_of_the_entry() {
        let mut c = clicker(P {
            styles: vec![Affinity, Servant],
            ..P::default()
        });
        let usage = Atk::direct(DirectCardSequence::parse("?aaa").unwrap())
            .unwrap()
            .to_np_usage();
        let set = |taps: Vec<CommandCard>| -> std::collections::HashSet<CommandCard> {
            taps.into_iter().collect()
        };

        assert_eq!(set(c.click_with(0, 0, &usage)), set(faces(&[B, C, A])));
        assert_eq!(set(c.click_with(1, 0, &usage)), set(faces(&[B, C, E])));
    }

    #[test]
    fn different_servant_orders_per_wave_use_the_entry_of_the_wave() {
        let base = profile(P {
            flags: vec![true, true],
            ..P::default()
        });
        let differing = ExecutionProfile {
            card_priority: base.card_priority.clone(),
            card_priority_split: CardPrioritySplit::Wave,
            card_priority_style: Affinity,
            card_priority_styles: vec![Affinity, Affinity],
            servant_card_priority: base.servant_card_priority.clone(),
            use_servant_priorities: vec![true, true],
            servant_priority: ServantPriorityPerWave::of("1,2,3,4,5,6\n2,1,3,4,5,6").unwrap(),
            ..battle::test_execution_profile()
        };
        let mut c = Clicker::new(differing);

        assert_eq!(c.click(0, 0), faces(&[A, C, E]));
        assert_eq!(c.click(1, 0), faces(&[E, B, A]));
        assert_eq!(c.click(2, 0), faces(&[E, B, A]));
    }
}
