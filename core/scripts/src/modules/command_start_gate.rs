use super::unsupported_settings::refuse_card_count_start;
use crate::entrypoints::auto_battle::ExitReason;
use crate::enums::command_start_mode::CommandStartMode;
use crate::models::battle::command_position::CommandPosition;
use crate::prefs::battle_config::BattleConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandStartGate {
    pub mode: CommandStartMode,
    waiting_turns: i32,
}

impl CommandStartGate {
    pub fn new(config: &BattleConfig) -> Result<Self, ExitReason> {
        refuse_card_count_start(config)?;
        Ok(Self {
            mode: config.command_start_mode,
            waiting_turns: 0,
        })
    }

    pub fn waiting_turns(&self) -> i32 {
        self.waiting_turns
    }

    pub fn is_waiting(&self) -> bool {
        self.mode == CommandStartMode::CardCount
    }

    pub fn position(&self, stage: i32, turn: i32, total_turns: i32) -> CommandPosition {
        CommandPosition::new(stage, turn, total_turns.wrapping_sub(1).max(0))
    }

    pub fn next_run(&mut self) {
        self.waiting_turns = 0;
    }
}
