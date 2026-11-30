use crate::entrypoints::auto_battle::ExitReason;
use crate::enums::game_server_enum::GameServer;
use crate::prefs::battle_config::BattleConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnLimitRetreat {
    enabled: bool,
    turns: i32,
    stop_after_streak: bool,
    streak_count: i32,
    game_server: GameServer,
    count: i32,
    wipe_count: i32,
    streak: i32,
    pending: bool,
    pub disabled: bool,
}

impl TurnLimitRetreat {
    pub fn new(config: &BattleConfig, game_server: GameServer) -> Self {
        Self {
            enabled: config.turn_limit_retreat_enabled,
            turns: config.turn_limit_retreat_turns,
            stop_after_streak: config.turn_limit_retreat_stop_after_streak,
            streak_count: config.turn_limit_retreat_streak_count,
            game_server,
            count: 0,
            wipe_count: 0,
            streak: 0,
            pending: false,
            disabled: false,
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

    pub fn count(&self) -> i32 {
        self.count
    }

    pub fn wipe_count(&self) -> i32 {
        self.wipe_count
    }

    pub fn turn_limit_count(&self) -> i32 {
        self.count - self.wipe_count
    }

    pub fn streak(&self) -> i32 {
        self.streak
    }

    pub fn pending(&self) -> bool {
        self.pending
    }

    pub fn would_retreat(&self, effective_turn: i32) -> bool {
        if !self.is_enabled() || self.disabled || !self.is_supported_server() {
            return false;
        }
        !(self.limit_turns() < 1 || effective_turn < self.limit_turns())
    }

    pub fn should_retreat(&mut self, effective_turn: i32) -> bool {
        if !self.would_retreat(effective_turn) {
            return false;
        }
        self.pending = true;
        true
    }

    pub fn record_wipe_withdraw(&mut self) {
        self.count += 1;
        self.wipe_count += 1;
        self.streak += 1;
    }

    pub fn check_streak(&self) -> Result<(), ExitReason> {
        if !self.stop_after_streak {
            return Ok(());
        }
        let limit = self.streak_count.max(1);
        if self.streak >= limit {
            return Err(ExitReason::TurnLimitRetreatStreak(limit));
        }
        Ok(())
    }

    pub fn on_run_cleared(&mut self) {
        self.streak = 0;
    }
}
