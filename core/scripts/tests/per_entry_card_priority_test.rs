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
