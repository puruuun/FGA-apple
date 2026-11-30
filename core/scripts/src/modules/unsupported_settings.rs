use crate::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use crate::enums::command_start_mode::CommandStartMode;
use crate::prefs::battle_config::BattleConfig;

pub fn refuse_unsupported(config: &BattleConfig) -> Result<(), ExitReason> {
    if config.command_start_mode == CommandStartMode::CardCount {
        return Err(ExitReason::UnsupportedSetting(
            UnsupportedSetting::CardCountStart,
        ));
    }
    if config.turn_limit_retreat_enabled {
        return Err(ExitReason::UnsupportedSetting(
            UnsupportedSetting::TurnLimitRetreat,
        ));
    }
    Ok(())
}
