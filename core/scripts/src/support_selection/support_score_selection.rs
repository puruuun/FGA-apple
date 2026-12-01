use std::cell::Cell;

use automata::AutomataApi;

use crate::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use crate::enums::game_server_enum::GameServer;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::{ScriptLog, ScriptNotify};
use crate::prefs::support_preferences::SupportPreferences;
use crate::script_error::ScriptResult;

#[derive(Debug, Default)]
pub struct SupportScoreSelection {
    grand_ignored_notice_shown: Cell<bool>,
}

impl SupportScoreSelection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn shows_grand_score(server: GameServer) -> bool {
        matches!(server, GameServer::Jp(_))
    }

    pub fn check<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        support_prefs: &SupportPreferences,
    ) -> ScriptResult<bool> {
        let check_class = support_prefs.score62_check;
        let grand_requested = support_prefs.grand_score16_check;
        let game_server = fgo.prefs.game_server();
        if grand_requested && !Self::shows_grand_score(game_server) {
            self.notice_grand_ignored(fgo, game_server);
        }
        let check_grand = grand_requested && Self::shows_grand_score(game_server);
        if !check_class && !check_grand {
            return Ok(true);
        }
        let setting = if check_class {
            UnsupportedSetting::SupportScore62
        } else {
            UnsupportedSetting::SupportGrandScore16
        };
        Err(ExitReason::UnsupportedSetting(setting).into())
    }

    fn notice_grand_ignored<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        game_server: GameServer,
    ) {
        if self.grand_ignored_notice_shown.get() {
            return;
        }
        self.grand_ignored_notice_shown.set(true);
        fgo.messages.log(ScriptLog::GrandScoreIgnored {
            server: game_server.simple().to_string(),
        });
        fgo.messages.notify(ScriptNotify::GrandScoreNotSupported);
    }
}
