use crate::enums::brave_chain_enum::BraveChainEnum;
use crate::enums::card_priority_split::CardPrioritySplit;
use crate::enums::card_priority_style::CardPriorityStyle;
use crate::enums::command_start_mode::CommandStartMode;
use crate::enums::shuffle_cards_enum::ShuffleCardsEnum;
use crate::models::auto_skill_action::AutoSkillAction;
use crate::models::auto_skill_command::AutoSkillCommand;
use crate::models::per_entry_settings;
use crate::prefs::battle_config::BattleConfig;
use crate::prefs::execution_profile::ExecutionProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FaceCardReasonKind {
    ServantStyle,
    ServantPriority,
    BraveChains,
    NpMatchingShuffle,
    HakunoShuffle,
    CardCountStart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FaceCardReason {
    pub kind: FaceCardReasonKind,
    pub entry: Option<i32>,
    pub profile: i32,
    pub turn_split: bool,
}

impl FaceCardReason {
    pub fn new(kind: FaceCardReasonKind) -> Self {
        Self {
            kind,
            entry: None,
            profile: 0,
            turn_split: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FaceCardCheckDecision {
    pub enabled: bool,
    pub reason: Option<FaceCardReason>,
}

impl FaceCardCheckDecision {
    pub fn to_log_text(&self) -> String {
        let reason = match self.reason {
            Some(reason) if self.enabled => reason,
            _ => return "face-card check: off".to_string(),
        };
        let name = match reason.kind {
            FaceCardReasonKind::ServantStyle => "servant style",
            FaceCardReasonKind::ServantPriority => "servant priority",
            FaceCardReasonKind::BraveChains => "brave chains",
            FaceCardReasonKind::NpMatchingShuffle => "NP-matching shuffle",
            FaceCardReasonKind::HakunoShuffle => "Hakuno shuffle",
            FaceCardReasonKind::CardCountStart => "card-count start",
        };
        let entry = reason
            .entry
            .map(|entry| format!(", entry {}", entry + 1))
            .unwrap_or_default();
        let profile = match reason.profile {
            1 => ", secondary",
            2 => ", tertiary",
            _ => "",
        };
        format!("face-card check: on ({name}{entry}{profile})")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileInput {
    pub skill_command: String,
    pub entry_count: i32,
    pub priority_split: CardPrioritySplit,
    pub legacy_style: CardPriorityStyle,
    pub styles: Vec<CardPriorityStyle>,
    pub legacy_servant_priority: bool,
    pub servant_priorities: Vec<bool>,
    pub brave_chains: Vec<BraveChainEnum>,
}

impl ProfileInput {
    pub fn of(
        source: &ExecutionProfile,
    ) -> Result<ProfileInput, crate::models::model_error::ModelError> {
        let entry_count = source.card_priority.clone()?.len();
        Ok(ProfileInput {
            skill_command: source.skill_command.clone(),
            entry_count: i32::try_from(entry_count).unwrap_or(i32::MAX),
            priority_split: source.card_priority_split,
            legacy_style: source.card_priority_style,
            styles: source.card_priority_styles.clone(),
            legacy_servant_priority: source.use_servant_priority,
            servant_priorities: source.use_servant_priorities.clone(),
            brave_chains: source.brave_chains.clone(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub command_start_mode: CommandStartMode,
    pub secondary_start_enabled: bool,
    pub shuffle_cards: ShuffleCardsEnum,
    pub primary: ProfileInput,
    pub secondary: ProfileInput,
    pub tertiary_start_enabled: bool,
    pub tertiary: ProfileInput,
}

impl Input {
    pub fn new(
        command_start_mode: CommandStartMode,
        secondary_start_enabled: bool,
        shuffle_cards: ShuffleCardsEnum,
        primary: ProfileInput,
        secondary: ProfileInput,
    ) -> Input {
        Input {
            command_start_mode,
            secondary_start_enabled,
            shuffle_cards,
            primary,
            tertiary_start_enabled: false,
            tertiary: secondary.clone(),
            secondary,
        }
    }

    pub fn of(config: &BattleConfig) -> Result<Input, crate::models::model_error::ModelError> {
        let both = config.secondary_start_enabled && config.tertiary_start_enabled;
        Ok(Input {
            command_start_mode: config.command_start_mode,
            secondary_start_enabled: config.secondary_start_enabled,
            shuffle_cards: config.shuffle_cards,
            primary: ProfileInput::of(&config.execution)?,
            secondary: ProfileInput::of(&config.secondary_execution)?,
            tertiary_start_enabled: both,
            tertiary: if both {
                ProfileInput::of(&config.tertiary_execution)?
            } else {
                ProfileInput::of(&config.secondary_execution)?
            },
        })
    }
}

pub fn decide_config(
    config: &BattleConfig,
) -> Result<FaceCardCheckDecision, crate::models::model_error::ModelError> {
    Ok(decide(&Input::of(config)?))
}

pub fn decide(input: &Input) -> FaceCardCheckDecision {
    let card_count = input.command_start_mode == CommandStartMode::CardCount;
    let mut profiles: Vec<&ProfileInput> = vec![&input.primary];
    if card_count && input.secondary_start_enabled {
        profiles.push(&input.secondary);
    }
    if card_count && input.secondary_start_enabled && input.tertiary_start_enabled {
        profiles.push(&input.tertiary);
    }

    let on = |reason: FaceCardReason| FaceCardCheckDecision {
        enabled: true,
        reason: Some(reason),
    };

    for (index, profile) in profiles.iter().enumerate() {
        if let Some(reason) = entry_reason(profile, index_of(index)) {
            return on(reason);
        }
    }
    if input.shuffle_cards == ShuffleCardsEnum::NoNPMatching {
        return on(FaceCardReason::new(FaceCardReasonKind::NpMatchingShuffle));
    }
    for (index, profile) in profiles.iter().enumerate() {
        if has_hakuno_shuffle(&profile.skill_command) {
            return on(FaceCardReason {
                profile: index_of(index),
                ..FaceCardReason::new(FaceCardReasonKind::HakunoShuffle)
            });
        }
    }
    if card_count {
        return on(FaceCardReason::new(FaceCardReasonKind::CardCountStart));
    }
    FaceCardCheckDecision {
        enabled: false,
        reason: None,
    }
}

fn index_of(index: usize) -> i32 {
    i32::try_from(index).unwrap_or(i32::MAX)
}

fn len_of<T>(values: &[T]) -> i32 {
    i32::try_from(values.len()).unwrap_or(i32::MAX)
}

fn entry_reason(profile: &ProfileInput, index: i32) -> Option<FaceCardReason> {
    let styles = per_entry_settings::with_legacy(&profile.styles, profile.legacy_style);
    let flags = per_entry_settings::with_legacy(
        &profile.servant_priorities,
        profile.legacy_servant_priority,
    );
    let entries = 1
        .max(profile.entry_count)
        .max(len_of(&profile.styles))
        .max(len_of(&profile.servant_priorities))
        .max(len_of(&profile.brave_chains));
    let turn_split = profile.priority_split == CardPrioritySplit::Turn;

    let reason = |kind: FaceCardReasonKind, entry: i32| FaceCardReason {
        kind,
        entry: Some(entry),
        profile: index,
        turn_split,
    };

    for entry in 0..entries {
        if per_entry_settings::at(&styles, entry, CardPriorityStyle::Affinity)
            == CardPriorityStyle::Servant
        {
            return Some(reason(FaceCardReasonKind::ServantStyle, entry));
        }
        if per_entry_settings::at(&flags, entry, false) {
            return Some(reason(FaceCardReasonKind::ServantPriority, entry));
        }
        if per_entry_settings::at(&profile.brave_chains, entry, BraveChainEnum::None)
            != BraveChainEnum::None
        {
            return Some(reason(FaceCardReasonKind::BraveChains, entry));
        }
    }
    None
}

fn has_hakuno_shuffle(command: &str) -> bool {
    match AutoSkillCommand::parse(command) {
        Ok(parsed) => parsed.stages().iter().any(|turns| {
            turns.iter().any(|actions| {
                actions
                    .iter()
                    .any(|action| matches!(action, AutoSkillAction::ShuffleUntil(_)))
            })
        }),
        Err(_) => false,
    }
}
