#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use scripts::enums::card_type_enum::CardTypeEnum;
use scripts::models::model_error::ModelError;
use scripts::models::servant_card_key::ServantCardKey;
use scripts::models::servant_card_priority_per_wave::ServantCardPriorityPerWave;

const INTERLEAVED: &str = "1B,2B,1A,3Q,2A,1Q,3B,3A,2Q";

fn servant_priority(entries: &[&str]) -> ServantCardPriorityPerWave {
    ServantCardPriorityPerWave::of(&entries.join("\n")).unwrap()
}

fn join(keys: &[ServantCardKey]) -> String {
    let parts: Vec<String> = keys.iter().map(ToString::to_string).collect();
    parts.join(",")
}

#[test]
fn lists_round_trip_through_their_stored_text() {
    let list = servant_priority(&[INTERLEAVED, "3Q,3B,3A,2Q,2B,2A,1Q,1B,1A"]);

    let restored = ServantCardPriorityPerWave::of(&list.to_string()).unwrap();

    assert_eq!(restored.to_string(), list.to_string());
    assert_eq!(restored.len(), 2);
    assert_eq!(join(restored.at_wave(0)), INTERLEAVED);
}

#[test]
fn ten_entries_are_stored() {
    let all = ServantCardKey::all();
    let entries: Vec<String> = (0..10)
        .map(|rotation| {
            let mut rotated = all.clone();
            rotated.rotate_left(rotation);
            join(&rotated)
        })
        .collect();

    let list = ServantCardPriorityPerWave::of(&entries.join("\n")).unwrap();

    assert_eq!(list.len(), 10);
    assert_eq!(
        ServantCardPriorityPerWave::of(&list.to_string())
            .unwrap()
            .to_string(),
        list.to_string()
    );
}

#[test]
fn blank_settings_give_the_default_order() {
    assert_eq!(
        ServantCardPriorityPerWave::of("").unwrap().to_string(),
        "1B,1A,1Q,2B,2A,2Q,3B,3A,3Q"
    );
    assert_eq!(ServantCardPriorityPerWave::default().len(), 1);
}

#[test]
fn old_affinity_text_is_rejected_so_settings_fall_back_to_the_default() {
    for text in [
        "WB, WA, WQ, B, A, Q, RB, RA, RQ",
        "1B,1A,1Q,2B,2A,2Q,3B,3A",
        "1B,1B,1Q,2B,2A,2Q,3B,3A,3Q",
        "4B,1A,1Q,2B,2A,2Q,3B,3A,3Q",
    ] {
        assert!(
            matches!(
                ServantCardPriorityPerWave::of(text),
                Err(ModelError::IllegalArgument(_))
            ),
            "{text}"
        );
    }
}

#[test]
fn keys_parse_and_print() {
    assert_eq!(
        ServantCardKey::parse("2a"),
        Some(ServantCardKey::new(2, CardTypeEnum::Arts).unwrap())
    );
    assert_eq!(ServantCardKey::parse("3X"), None);
    assert_eq!(ServantCardKey::parse("0B"), None);
    assert_eq!(
        ServantCardKey::new(3, CardTypeEnum::Quick)
            .unwrap()
            .to_string(),
        "3Q"
    );
    assert_eq!(ServantCardKey::all().len(), 9);
}

#[path = "common/battle.rs"]
mod battle;

mod sorting {
    use super::{INTERLEAVED, battle, servant_priority};
    use scripts::enums::brave_chain_enum::BraveChainEnum;
    use scripts::enums::card_affinity_enum::CardAffinityEnum;
    use scripts::enums::card_priority_style::CardPriorityStyle;
    use scripts::enums::card_type_enum::CardTypeEnum;
    use scripts::models::card_priority_per_wave::CardPriorityPerWave;
    use scripts::models::command_card::Face::{self, A, B, C, D, E};
    use scripts::models::field_slot::FieldSlot;
    use scripts::models::parsed_card::ParsedCard;
    use scripts::models::servant_card_priority_per_wave::ServantCardPriorityPerWave;
    use scripts::models::servant_priority_per_wave::ServantPriorityPerWave;
    use scripts::models::team_slot::TeamSlot;
    use scripts::modules::battle_execution::BattleExecution;
    use scripts::modules::face_card_priority::FaceCardPriority;
    use scripts::prefs::execution_profile::ExecutionProfile;

    fn card(
        face: Face,
        slot: Option<FieldSlot>,
        r#type: CardTypeEnum,
        affinity: CardAffinityEnum,
        stunned: bool,
    ) -> ParsedCard {
        let servant = match slot {
            Some(FieldSlot::A) => TeamSlot::A,
            Some(FieldSlot::B) => TeamSlot::B,
            Some(FieldSlot::C) => TeamSlot::C,
            None => TeamSlot::Unknown,
        };
        ParsedCard {
            affinity,
            is_stunned: stunned,
            ..ParsedCard::new(face, servant, slot, r#type)
        }
    }

    fn plain(face: Face, slot: FieldSlot, r#type: CardTypeEnum) -> ParsedCard {
        card(face, Some(slot), r#type, CardAffinityEnum::Normal, false)
    }

    fn hand() -> Vec<ParsedCard> {
        vec![
            plain(A, FieldSlot::A, CardTypeEnum::Buster),
            plain(B, FieldSlot::B, CardTypeEnum::Arts),
            plain(C, FieldSlot::A, CardTypeEnum::Arts),
            plain(D, FieldSlot::C, CardTypeEnum::Quick),
            plain(E, FieldSlot::B, CardTypeEnum::Buster),
        ]
    }

    fn sorter(list: ServantCardPriorityPerWave) -> FaceCardPriority {
        FaceCardPriority::single(
            CardPriorityPerWave::default(),
            Some(ServantPriorityPerWave::default()),
            CardPriorityStyle::Servant,
            list,
        )
    }

    fn sorted(priority: &FaceCardPriority, cards: &[ParsedCard], stage: i32) -> Vec<Face> {
        battle::faces(&priority.sort(cards, stage).unwrap())
    }

    #[test]
    fn cards_interleave_across_servants_in_list_order() {
        let sorted = sorted(&sorter(servant_priority(&[INTERLEAVED])), &hand(), 0);

        assert_eq!(sorted, vec![A, E, C, D, B]);
    }

    #[test]
    fn affinity_and_the_servant_priority_toggle_do_not_matter() {
        let weak_hand: Vec<ParsedCard> = hand()
            .into_iter()
            .map(|card| ParsedCard {
                affinity: CardAffinityEnum::Weak,
                ..card
            })
            .collect();

        assert_eq!(
            sorted(&sorter(servant_priority(&[INTERLEAVED])), &weak_hand, 0),
            vec![A, E, C, D, B]
        );
    }

    #[test]
    fn cards_with_the_same_position_and_type_keep_the_hand_order() {
        let twins = vec![
            plain(E, FieldSlot::B, CardTypeEnum::Buster),
            plain(C, FieldSlot::A, CardTypeEnum::Buster),
            plain(A, FieldSlot::B, CardTypeEnum::Buster),
            card(
                D,
                Some(FieldSlot::A),
                CardTypeEnum::Buster,
                CardAffinityEnum::Weak,
                false,
            ),
        ];

        let sorted = sorted(
            &sorter(servant_priority(&["2B,1B,1A,1Q,2A,2Q,3B,3A,3Q"])),
            &twins,
            0,
        );

        assert_eq!(sorted, vec![E, A, C, D]);
    }

    #[test]
    fn stunned_unknown_type_and_unknown_position_cards_go_last_in_hand_order() {
        let mixed = vec![
            card(
                A,
                Some(FieldSlot::A),
                CardTypeEnum::Unknown,
                CardAffinityEnum::Normal,
                true,
            ),
            card(B, None, CardTypeEnum::Arts, CardAffinityEnum::Normal, false),
            plain(C, FieldSlot::C, CardTypeEnum::Quick),
            card(
                D,
                Some(FieldSlot::A),
                CardTypeEnum::Arts,
                CardAffinityEnum::Normal,
                true,
            ),
            plain(E, FieldSlot::B, CardTypeEnum::Buster),
        ];

        let sorted = sorted(
            &sorter(servant_priority(&["3Q,2B,1A,1B,1Q,2A,2Q,3B,3A"])),
            &mixed,
            0,
        );

        assert_eq!(sorted, vec![C, E, A, B, D]);
    }

    #[test]
    fn each_entry_has_its_own_list_and_the_last_one_repeats() {
        let list = servant_priority(&[INTERLEAVED, "3Q,3B,3A,2Q,2B,2A,1Q,1B,1A"]);
        let sorter = sorter(list);

        assert_eq!(sorted(&sorter, &hand(), 0), vec![A, E, C, D, B]);
        assert_eq!(sorted(&sorter, &hand(), 1), vec![D, E, B, A, C]);
        assert_eq!(sorted(&sorter, &hand(), 9), vec![D, E, B, A, C]);
    }

    #[test]
    fn affinity_style_is_unchanged_by_the_servant_list() {
        let affinity = FaceCardPriority::single(
            CardPriorityPerWave::default(),
            None,
            CardPriorityStyle::Affinity,
            servant_priority(&[INTERLEAVED]),
        );
        let plain = FaceCardPriority::single(
            CardPriorityPerWave::default(),
            None,
            CardPriorityStyle::Affinity,
            ServantCardPriorityPerWave::default(),
        );

        assert_eq!(
            sorted(&affinity, &battle::lineup1(), 0),
            sorted(&plain, &battle::lineup1(), 0)
        );
        assert_eq!(
            sorted(&affinity, &battle::lineup1(), 0),
            vec![A, E, B, C, D]
        );
    }

    fn profile() -> ExecutionProfile {
        ExecutionProfile {
            card_priority_style: CardPriorityStyle::Servant,
            servant_card_priority: servant_priority(&[INTERLEAVED]),
            use_servant_priority: true,
            servant_priority: ServantPriorityPerWave::of("3,2,1").unwrap(),
            brave_chains: vec![BraveChainEnum::WithNP, BraveChainEnum::Avoid],
            rearrange_cards: vec![true, true],
            ..battle::test_execution_profile()
        }
    }

    #[test]
    fn servant_style_ignores_the_stored_brave_chains_rearrange_and_servant_priority() {
        let execution = BattleExecution::new(&battle::battle_config(profile())).unwrap();
        let active = execution.active();

        assert_eq!(active.brave_chain_at(0), BraveChainEnum::None);
        assert!(!active.rearrange_at(0));
        assert_eq!(sorted(&active.priority, &hand(), 0), vec![A, E, C, D, B]);
    }

    #[test]
    fn affinity_style_keeps_the_stored_settings() {
        let stored = profile();
        let affinity = ExecutionProfile {
            use_servant_priority: true,
            servant_priority: stored.servant_priority.clone(),
            brave_chains: stored.brave_chains.clone(),
            rearrange_cards: stored.rearrange_cards.clone(),
            ..battle::test_execution_profile()
        };
        let execution = BattleExecution::new(&battle::battle_config(affinity.clone())).unwrap();
        let active = execution.active();

        assert_eq!(active.brave_chain_at(0), affinity.brave_chains[0]);
        assert_eq!(active.rearrange_at(0), affinity.rearrange_cards[0]);
        assert_eq!(sorted(&active.priority, &hand(), 0)[0], D);
    }
}

#[path = "common/fakes.rs"]
mod fakes;

mod clicking {
    use super::{INTERLEAVED, battle, fakes, servant_priority};
    use fakes::{FakeCaster, World};
    use scripts::enums::brave_chain_enum::BraveChainEnum;
    use scripts::enums::card_priority_style::CardPriorityStyle;
    use scripts::enums::card_type_enum::CardTypeEnum;
    use scripts::models::battle::command_position::CommandPosition;
    use scripts::models::command_card::CommandCard;
    use scripts::models::command_card::Face::{self, A, B, C, D, E};
    use scripts::models::field_slot::FieldSlot;
    use scripts::models::np_usage::NPUsage;
    use scripts::models::parsed_card::ParsedCard;
    use scripts::models::team_slot::TeamSlot;
    use scripts::modules::battle_execution::BattleExecution;
    use scripts::prefs::execution_profile::ExecutionProfile;

    fn card(face: Face, slot: FieldSlot, r#type: CardTypeEnum) -> ParsedCard {
        let servant = match slot {
            FieldSlot::A => TeamSlot::A,
            FieldSlot::B => TeamSlot::B,
            FieldSlot::C => TeamSlot::C,
        };
        ParsedCard::new(face, servant, Some(slot), r#type)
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

    fn clicked(profile: ExecutionProfile) -> Vec<CommandCard> {
        let world = World::basic();
        let caster = FakeCaster::new();
        let mut state = fakes::state();
        state.next_stage();
        state.command_position = Some(CommandPosition::new(0, 0, 0));
        let execution = BattleExecution::new(&battle::battle_config(profile)).unwrap();
        fakes::click_cards(
            &world,
            &execution,
            &fakes::deployed(&[(FieldSlot::A, TeamSlot::A)]),
            &state,
            &caster,
            &hand(),
            &NPUsage::none(),
            false,
        )
        .unwrap();
        caster.taps()
    }

    fn faces(list: &[Face]) -> Vec<CommandCard> {
        list.iter().map(|f| CommandCard::Face(*f)).collect()
    }

    #[test]
    fn servant_style_clicks_exactly_the_sorted_order_despite_brave_chains_and_rearrange() {
        for chain in BraveChainEnum::ENTRIES.iter().copied() {
            let p = ExecutionProfile {
                card_priority_style: CardPriorityStyle::Servant,
                servant_card_priority: servant_priority(&[INTERLEAVED]),
                brave_chains: vec![chain],
                rearrange_cards: vec![true],
                ..battle::test_execution_profile()
            };

            assert_eq!(clicked(p), faces(&[A, E, C]));
        }
    }

    #[test]
    fn affinity_style_still_rearranges() {
        let p = ExecutionProfile {
            rearrange_cards: vec![true],
            ..battle::test_execution_profile()
        };

        let plain = clicked(battle::test_execution_profile());
        let rearranged = clicked(p);

        assert_eq!(rearranged, vec![plain[0], plain[2], plain[1]]);
    }
}
