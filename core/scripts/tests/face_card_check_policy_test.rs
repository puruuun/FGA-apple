#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;

use scripts::enums::brave_chain_enum::BraveChainEnum;
use scripts::enums::card_priority_split::CardPrioritySplit;
use scripts::enums::card_priority_style::CardPriorityStyle;
use scripts::enums::command_start_mode::CommandStartMode;
use scripts::enums::shuffle_cards_enum::ShuffleCardsEnum;
use scripts::models::card_priority_per_wave::CardPriorityPerWave;
use scripts::modules::face_card_check_policy::{
    self, FaceCardCheckDecision, FaceCardReason, FaceCardReasonKind, Input, ProfileInput,
};
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::execution_profile::ExecutionProfile;

const HAKUNO: &str = "aH{3:1b2}";

#[derive(Clone)]
struct P {
    skill_command: &'static str,
    entry_count: i32,
    split: CardPrioritySplit,
    legacy_style: CardPriorityStyle,
    styles: Vec<CardPriorityStyle>,
    legacy_servant_priority: bool,
    servant_priorities: Vec<bool>,
    brave_chains: Vec<BraveChainEnum>,
}

impl Default for P {
    fn default() -> Self {
        P {
            skill_command: "",
            entry_count: 3,
            split: CardPrioritySplit::Wave,
            legacy_style: CardPriorityStyle::Affinity,
            styles: Vec::new(),
            legacy_servant_priority: false,
            servant_priorities: Vec::new(),
            brave_chains: Vec::new(),
        }
    }
}

fn profile(p: P) -> ProfileInput {
    ProfileInput {
        skill_command: p.skill_command.to_string(),
        entry_count: p.entry_count,
        priority_split: p.split,
        legacy_style: p.legacy_style,
        styles: p.styles,
        legacy_servant_priority: p.legacy_servant_priority,
        servant_priorities: p.servant_priorities,
        brave_chains: p.brave_chains,
    }
}

struct I {
    command_start_mode: CommandStartMode,
    secondary_start_enabled: bool,
    shuffle_cards: ShuffleCardsEnum,
    primary: P,
    secondary: P,
    tertiary_start_enabled: bool,
    tertiary: P,
}

impl Default for I {
    fn default() -> Self {
        I {
            command_start_mode: CommandStartMode::Basic,
            secondary_start_enabled: false,
            shuffle_cards: ShuffleCardsEnum::None,
            primary: P::default(),
            secondary: P::default(),
            tertiary_start_enabled: false,
            tertiary: P::default(),
        }
    }
}

fn input(i: I) -> Input {
    Input::new(
        i.command_start_mode,
        i.secondary_start_enabled,
        i.shuffle_cards,
        profile(i.primary),
        profile(i.secondary),
    )
}

fn execution(p: &P) -> ExecutionProfile {
    ExecutionProfile {
        skill_command: p.skill_command.to_string(),
        card_priority: Ok(CardPriorityPerWave::default()),
        card_priority_split: p.split,
        card_priority_style: p.legacy_style,
        card_priority_styles: p.styles.clone(),
        use_servant_priority: p.legacy_servant_priority,
        use_servant_priorities: p.servant_priorities.clone(),
        brave_chains: p.brave_chains.clone(),
        ..battle::test_execution_profile()
    }
}

fn config(i: I) -> BattleConfig {
    let mut config = battle::battle_config(execution(&i.primary));
    config.command_start_mode = i.command_start_mode;
    config.secondary_start_enabled = i.secondary_start_enabled;
    config.shuffle_cards = i.shuffle_cards;
    config.secondary_execution = execution(&i.secondary);
    config.tertiary_start_enabled = i.tertiary_start_enabled;
    config.tertiary_execution = execution(&i.tertiary);
    config
}

fn decide_config(i: I) -> FaceCardCheckDecision {
    face_card_check_policy::decide_config(&config(i)).unwrap()
}

fn reason(kind: FaceCardReasonKind, entry: Option<i32>, profile: i32) -> FaceCardReason {
    FaceCardReason {
        kind,
        entry,
        profile,
        turn_split: false,
    }
}

fn assert_reason(expected: FaceCardReason, input: Input) {
    let decision = face_card_check_policy::decide(&input);
    assert!(decision.enabled);
    assert_eq!(decision.reason, Some(expected));
}

#[test]
fn tertiary_profile_counts_only_with_card_count_mode_and_both_later_starts_on() {
    let needy = P {
        styles: vec![CardPriorityStyle::Servant],
        ..P::default()
    };
    let decide = |mode: CommandStartMode, second: bool, third: bool| {
        decide_config(I {
            command_start_mode: mode,
            secondary_start_enabled: second,
            tertiary_start_enabled: third,
            tertiary: needy.clone(),
            ..I::default()
        })
    };
    assert_eq!(
        decide(CommandStartMode::CardCount, true, true).reason,
        Some(reason(FaceCardReasonKind::ServantStyle, Some(0), 2))
    );
    assert_eq!(
        decide(CommandStartMode::CardCount, true, true).to_log_text(),
        "face-card check: on (servant style, entry 1, tertiary)"
    );
    for (mode, second, third) in [
        (CommandStartMode::CardCount, false, true),
        (CommandStartMode::Basic, true, true),
        (CommandStartMode::CardCount, true, false),
    ] {
        assert_eq!(
            (mode == CommandStartMode::CardCount).then_some(FaceCardReasonKind::CardCountStart),
            decide(mode, second, third).reason.map(|r| r.kind)
        );
    }
}

#[test]
fn nothing_needing_faces_turns_the_check_off() {
    let decision = face_card_check_policy::decide(&input(I::default()));
    assert!(!decision.enabled);
    assert_eq!(decision.reason, None);
    assert_eq!(decision.to_log_text(), "face-card check: off");
}

#[test]
fn servant_style_on_an_entry_turns_it_on() {
    assert_reason(
        reason(FaceCardReasonKind::ServantStyle, Some(1), 0),
        input(I {
            primary: P {
                styles: vec![CardPriorityStyle::Affinity, CardPriorityStyle::Servant],
                ..P::default()
            },
            ..I::default()
        }),
    );
}

#[test]
fn servant_priority_on_an_affinity_entry_turns_it_on() {
    assert_reason(
        reason(FaceCardReasonKind::ServantPriority, Some(2), 0),
        input(I {
            primary: P {
                servant_priorities: vec![false, false, true],
                ..P::default()
            },
            ..I::default()
        }),
    );
}

#[test]
fn brave_chains_with_np_or_avoid_turn_it_on_and_the_log_says_where() {
    for chain in [BraveChainEnum::WithNP, BraveChainEnum::Avoid] {
        let decision = face_card_check_policy::decide(&input(I {
            primary: P {
                brave_chains: vec![BraveChainEnum::None, chain],
                ..P::default()
            },
            ..I::default()
        }));
        assert_eq!(
            decision.reason,
            Some(reason(FaceCardReasonKind::BraveChains, Some(1), 0))
        );
        assert_eq!(
            decision.to_log_text(),
            "face-card check: on (brave chains, entry 2)"
        );
    }
}

#[test]
fn brave_chains_none_does_not_count() {
    assert!(
        !face_card_check_policy::decide(&input(I {
            primary: P {
                brave_chains: vec![BraveChainEnum::None],
                ..P::default()
            },
            ..I::default()
        }))
        .enabled
    );
}

#[test]
fn brave_chains_on_a_servant_style_entry_do_not_count() {
    let servant_only = P {
        entry_count: 1,
        styles: vec![CardPriorityStyle::Servant],
        brave_chains: vec![BraveChainEnum::WithNP],
        ..P::default()
    };
    assert_eq!(
        face_card_check_policy::decide(&input(I {
            primary: servant_only,
            ..I::default()
        }))
        .reason
        .map(|r| r.kind),
        Some(FaceCardReasonKind::ServantStyle)
    );
    let mixed = P {
        entry_count: 2,
        styles: vec![CardPriorityStyle::Servant, CardPriorityStyle::Affinity],
        brave_chains: vec![BraveChainEnum::WithNP, BraveChainEnum::None],
        ..P::default()
    };
    assert_eq!(
        face_card_check_policy::decide(&input(I {
            primary: mixed,
            ..I::default()
        }))
        .reason
        .map(|r| r.kind),
        Some(FaceCardReasonKind::ServantStyle)
    );
}

#[test]
fn np_matching_shuffle_turns_it_on() {
    assert_reason(
        reason(FaceCardReasonKind::NpMatchingShuffle, None, 0),
        input(I {
            shuffle_cards: ShuffleCardsEnum::NoNPMatching,
            ..I::default()
        }),
    );
    assert!(
        !face_card_check_policy::decide(&input(I {
            shuffle_cards: ShuffleCardsEnum::NoEffective,
            ..I::default()
        }))
        .enabled
    );
}

#[test]
fn hakuno_shuffle_in_the_primary_command_turns_it_on() {
    assert_reason(
        reason(FaceCardReasonKind::HakunoShuffle, None, 0),
        input(I {
            primary: P {
                skill_command: HAKUNO,
                ..P::default()
            },
            ..I::default()
        }),
    );
}

#[test]
fn ordinary_skills_and_an_unparsable_command_do_not_count_as_hakuno_shuffle() {
    for command in ["abc,#,def", "aH{garbage"] {
        assert!(
            !face_card_check_policy::decide(&input(I {
                primary: P {
                    skill_command: command,
                    ..P::default()
                },
                ..I::default()
            }))
            .enabled
        );
    }
}

#[test]
fn card_count_start_mode_turns_it_on() {
    assert_reason(
        reason(FaceCardReasonKind::CardCountStart, None, 0),
        input(I {
            command_start_mode: CommandStartMode::CardCount,
            ..I::default()
        }),
    );
}

#[test]
fn secondary_profile_counts_only_when_active() {
    let needy = P {
        skill_command: HAKUNO,
        styles: vec![CardPriorityStyle::Servant],
        brave_chains: vec![BraveChainEnum::Avoid],
        ..P::default()
    };
    assert!(
        !face_card_check_policy::decide(&input(I {
            secondary_start_enabled: false,
            secondary: needy.clone(),
            ..I::default()
        }))
        .enabled
    );
    assert!(
        !face_card_check_policy::decide(&input(I {
            command_start_mode: CommandStartMode::Basic,
            secondary_start_enabled: true,
            secondary: needy.clone(),
            ..I::default()
        }))
        .enabled
    );
    assert_eq!(
        face_card_check_policy::decide(&input(I {
            command_start_mode: CommandStartMode::CardCount,
            secondary_start_enabled: false,
            secondary: needy.clone(),
            ..I::default()
        }))
        .reason
        .map(|r| r.kind),
        Some(FaceCardReasonKind::CardCountStart)
    );
    assert_reason(
        reason(FaceCardReasonKind::ServantStyle, Some(0), 1),
        input(I {
            command_start_mode: CommandStartMode::CardCount,
            secondary_start_enabled: true,
            secondary: needy,
            ..I::default()
        }),
    );
}

#[test]
fn hakuno_shuffle_in_the_secondary_command_counts_when_active() {
    assert_reason(
        reason(FaceCardReasonKind::HakunoShuffle, None, 1),
        input(I {
            command_start_mode: CommandStartMode::CardCount,
            secondary_start_enabled: true,
            secondary: P {
                skill_command: HAKUNO,
                ..P::default()
            },
            ..I::default()
        }),
    );
}

#[test]
fn legacy_single_values_apply_when_the_per_entry_lists_are_empty() {
    assert_reason(
        reason(FaceCardReasonKind::ServantStyle, Some(0), 0),
        input(I {
            primary: P {
                legacy_style: CardPriorityStyle::Servant,
                ..P::default()
            },
            ..I::default()
        }),
    );
    assert_reason(
        reason(FaceCardReasonKind::ServantPriority, Some(0), 0),
        input(I {
            primary: P {
                legacy_servant_priority: true,
                ..P::default()
            },
            ..I::default()
        }),
    );
}

#[test]
fn per_entry_lists_override_the_legacy_values() {
    let profile = P {
        legacy_style: CardPriorityStyle::Servant,
        styles: vec![CardPriorityStyle::Affinity],
        legacy_servant_priority: true,
        servant_priorities: vec![false],
        ..P::default()
    };
    assert!(
        !face_card_check_policy::decide(&input(I {
            primary: profile,
            ..I::default()
        }))
        .enabled
    );
}

#[test]
fn turn_split_reason_is_flagged() {
    let reason = face_card_check_policy::decide(&input(I {
        primary: P {
            split: CardPrioritySplit::Turn,
            servant_priorities: vec![true],
            ..P::default()
        },
        ..I::default()
    }))
    .reason;
    assert!(reason.unwrap().turn_split);
}

#[test]
fn deciding_from_a_battle_config_matches_deciding_from_its_input() {
    let primary = P {
        brave_chains: vec![BraveChainEnum::WithNP],
        ..P::default()
    };
    assert_eq!(
        face_card_check_policy::decide(&input(I {
            primary: primary.clone(),
            ..I::default()
        })),
        decide_config(I {
            primary,
            ..I::default()
        })
    );
    assert_eq!(
        face_card_check_policy::decide(&input(I {
            command_start_mode: CommandStartMode::CardCount,
            ..I::default()
        })),
        decide_config(I {
            command_start_mode: CommandStartMode::CardCount,
            ..I::default()
        })
    );
}
