use super::turn_limit_retreat::TurnLimitRetreat;
use crate::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use crate::enums::command_start_mode::CommandStartMode;
use crate::enums::game_server_enum::GameServer;
use crate::enums::support_selection_mode_enum::SupportSelectionModeEnum;
use crate::prefs::battle_config::BattleConfig;
use crate::prefs::support_preferences::SupportPreferences;
use crate::support_selection::support_score_selection::SupportScoreSelection;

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

pub fn refuse_unsupported_support(
    support: &SupportPreferences,
    game_server: GameServer,
) -> Result<(), ExitReason> {
    let preferred_reachable = support.selection_mode == SupportSelectionModeEnum::Preferred
        || support.fallback_to == SupportSelectionModeEnum::Preferred;
    if !preferred_reachable {
        return Ok(());
    }
    refuse_preferred_features(support, game_server)
}

pub fn refuse_preferred_features(
    support: &SupportPreferences,
    game_server: GameServer,
) -> Result<(), ExitReason> {
    let refuse = |setting| Err(ExitReason::UnsupportedSetting(setting));
    let append_enabled = support.append_skill_check
        && !support.preferred_servants.is_empty()
        && support.append_skills_max.iter().take(5).any(|max| *max);
    if append_enabled {
        return refuse(UnsupportedSetting::SupportAppendSkills);
    }
    if support.score62_check {
        return refuse(UnsupportedSetting::SupportScore62);
    }
    if support.grand_score16_check && SupportScoreSelection::shows_grand_score(game_server) {
        return refuse(UnsupportedSetting::SupportGrandScore16);
    }
    if support.np_level_check {
        return refuse(UnsupportedSetting::SupportNpLevel);
    }
    if !support.preferred_noble_phantasms.is_empty() {
        return refuse(UnsupportedSetting::SupportNoblePhantasms);
    }
    Ok(())
}

pub fn refuse_unsupported(
    config: &BattleConfig,
    game_server: GameServer,
) -> Result<(), ExitReason> {
    refuse_card_count_start(config)?;
    refuse_turn_limit_retreat(config, game_server)?;
    refuse_unsupported_support(&config.support, game_server)
}

#[derive(Debug, Clone, Copy)]
pub struct SupportedConfig<'c> {
    config: &'c BattleConfig,
    game_server: GameServer,
}

impl<'c> SupportedConfig<'c> {
    pub fn check(config: &'c BattleConfig, game_server: GameServer) -> Result<Self, ExitReason> {
        refuse_unsupported(config, game_server)?;
        Ok(Self {
            config,
            game_server,
        })
    }

    pub fn config(&self) -> &'c BattleConfig {
        self.config
    }

    pub fn game_server(&self) -> GameServer {
        self.game_server
    }
}
