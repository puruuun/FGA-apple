use crate::enums::game_server_enum::GameServer;
use crate::prefs::battle_config::BattleConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnLimitRetreat {
    enabled: bool,
    turns: i32,
    game_server: GameServer,
}

impl TurnLimitRetreat {
    pub fn new(config: &BattleConfig, game_server: GameServer) -> Self {
        Self {
            enabled: config.turn_limit_retreat_enabled,
            turns: config.turn_limit_retreat_turns,
            game_server,
        }
    }

    pub fn is_supported_server(&self) -> bool {
        matches!(self.game_server, GameServer::Kr | GameServer::Jp(_))
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn limit_turns(&self) -> i32 {
        if self.is_supported_server() {
            self.turns.max(0)
        } else {
            0
        }
    }

    pub fn would_retreat(&self, effective_turn: i32) -> bool {
        if !self.is_enabled() || !self.is_supported_server() {
            return false;
        }
        !(self.limit_turns() < 1 || effective_turn < self.limit_turns())
    }
}
