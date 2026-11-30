use super::face_card_priority::FaceCardPriority;
use super::unsupported_settings::refuse_card_count_start;
use crate::enums::brave_chain_enum::BraveChainEnum;
use crate::enums::card_priority_split::CardPrioritySplit;
use crate::enums::card_priority_style::CardPriorityStyle;
use crate::enums::shuffle_cards_enum::ShuffleCardsEnum;
use crate::models::auto_skill_command::AutoSkillCommand;
use crate::models::model_error::ModelError;
use crate::models::per_entry_settings;
use crate::models::spam_config::SpamConfigPerTeamSlot;
use crate::prefs::battle_config::BattleConfig;
use crate::prefs::execution_profile::ExecutionProfile;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub skill_command: AutoSkillCommand,
    pub priority_split: CardPrioritySplit,
    pub priority: FaceCardPriority,
    brave_chains: Vec<BraveChainEnum>,
    rearrange_cards: Vec<bool>,
}

impl Profile {
    pub fn new(source: &ExecutionProfile) -> ScriptResult<Profile> {
        let skill_command = AutoSkillCommand::parse(&source.skill_command)?;
        let priority_split = source.card_priority_split;
        let styles = per_entry_settings::with_legacy(
            &source.card_priority_styles,
            source.card_priority_style,
        );
        let servant_priority_flags = per_entry_settings::with_legacy(
            &source.use_servant_priorities,
            source.use_servant_priority,
        );
        let priority = FaceCardPriority::new(
            source.card_priority.clone()?,
            source.servant_priority.clone(),
            styles,
            servant_priority_flags,
            source.servant_card_priority.clone(),
        );
        Ok(Profile {
            skill_command,
            priority_split,
            priority,
            brave_chains: source.brave_chains.clone(),
            rearrange_cards: source.rearrange_cards.clone(),
        })
    }

    pub fn style_at(&self, entry: i32) -> CardPriorityStyle {
        self.priority.style_at(entry)
    }

    pub fn brave_chain_at(&self, entry: i32) -> BraveChainEnum {
        if self.style_at(entry) == CardPriorityStyle::Servant {
            BraveChainEnum::None
        } else {
            per_entry_settings::at(&self.brave_chains, entry, BraveChainEnum::None)
        }
    }

    pub fn rearrange_at(&self, entry: i32) -> bool {
        self.style_at(entry) != CardPriorityStyle::Servant
            && per_entry_settings::at(&self.rearrange_cards, entry, false)
    }

    pub fn priority_index(&self, stage: i32, total_turn: i32) -> i32 {
        if self.priority_split == CardPrioritySplit::Turn {
            total_turn
        } else {
            stage
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleExecution {
    primary: Profile,
    pub spam: SpamConfigPerTeamSlot,
    pub shuffle_cards: ShuffleCardsEnum,
    pub shuffle_cards_wave: i32,
    selected_index: Option<i32>,
}

impl BattleExecution {
    pub fn new(config: &BattleConfig) -> ScriptResult<BattleExecution> {
        refuse_card_count_start(config)?;
        let primary = Profile::new(&config.execution)?;
        let spam = SpamConfigPerTeamSlot::new(config.spam.clone());
        Ok(BattleExecution {
            primary,
            spam,
            shuffle_cards: config.shuffle_cards,
            shuffle_cards_wave: config.shuffle_cards_wave,
            selected_index: None,
        })
    }

    pub fn selected_index(&self) -> Option<i32> {
        self.selected_index
    }

    pub fn active(&self) -> &Profile {
        &self.primary
    }

    pub fn select(&mut self, index: i32) -> Result<(), ModelError> {
        if index != 0 {
            return Err(ModelError::illegal_argument("Failed requirement."));
        }
        if self
            .selected_index
            .is_some_and(|selected| selected != index)
        {
            return Err(ModelError::IllegalState(
                "Execution profile is already selected".to_string(),
            ));
        }
        self.selected_index = Some(index);
        Ok(())
    }

    pub fn next_run(&mut self) {
        self.selected_index = None;
    }
}
