use super::turn_limit_retreat::TurnLimitRetreat;
use crate::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use crate::enums::command_start_mode::CommandStartMode;
use crate::enums::game_server_enum::GameServer;
use crate::prefs::battle_config::BattleConfig;

pub fn refuse_card_count_start(config: &BattleConfig) -> Result<(), ExitReason> {
    if config.command_start_mode == CommandStartMode::CardCount {
        return Err(ExitReason::UnsupportedSetting(
            UnsupportedSetting::CardCountStart,
        ));
    }
    Ok(())
}

pub fn refuse_turn_limit_retreat(
    config: &BattleConfig,
    game_server: GameServer,
) -> Result<(), ExitReason> {
    let retreat = TurnLimitRetreat::new(config, game_server);
    if retreat.is_enabled() && retreat.limit_turns() >= 1 {
        return Err(ExitReason::UnsupportedSetting(
            UnsupportedSetting::TurnLimitRetreat,
        ));
    }
    Ok(())
}

pub fn refuse_unsupported(
    config: &BattleConfig,
    game_server: GameServer,
) -> Result<(), ExitReason> {
    refuse_card_count_start(config)?;
    refuse_turn_limit_retreat(config, game_server)
}
