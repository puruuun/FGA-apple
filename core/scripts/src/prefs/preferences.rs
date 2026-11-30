use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use automata::PlatformPrefs;

use super::i_preferences::IPreferences;
use super::per_server_config_prefs::PerServerConfigPrefs;
use super::pref_maker::{PrefMaker, PrefStore, PrefType};
use crate::enums::game_server_enum::GameServer;

const MASTER_SKILL_MENU_DELAY_DEFAULT_MS: i32 = 1500;
const MASTER_SKILL_MENU_DELAY_MIN_MS: i32 = 300;
const MASTER_SKILL_MENU_DELAY_MAX_MS: i32 = 3000;

static PREF_TYPES: LazyLock<BTreeMap<String, PrefType>> = LazyLock::new(|| {
    let mut maker = PrefMaker::schema_only();
    PrefsCore::read(&mut maker);
    maker.into_types()
});

fn milliseconds(value: i32) -> Duration {
    Duration::from_millis(u64::try_from(value).unwrap_or(0))
}

pub fn master_skill_menu_delay_of(stored_ms: i32) -> Duration {
    milliseconds(stored_ms.clamp(
        MASTER_SKILL_MENU_DELAY_MIN_MS,
        MASTER_SKILL_MENU_DELAY_MAX_MS,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefsCore {
    pub debug_mode: bool,
    pub min_similarity: i32,
    pub stage_counter_similarity: i32,
    pub stage_counter_new: bool,
    pub skill_delay: i32,
    pub master_skill_menu_delay: i32,
    pub wait_multiplier: i32,
    pub wait_before_turn: i32,
    pub wait_before_cards: i32,
    pub swipe_multiplier: i32,
    pub stop_after_this_run: bool,
}

impl PrefsCore {
    pub fn pref_types() -> &'static BTreeMap<String, PrefType> {
        &PREF_TYPES
    }

    pub fn from_store(store: &PrefStore) -> PrefsCore {
        PrefsCore::read(&mut PrefMaker::new(store))
    }

    fn read(maker: &mut PrefMaker) -> PrefsCore {
        let debug_mode = maker.bool("debug_mode", false);
        let min_similarity = maker.int("min_similarity", 80);
        let stage_counter_similarity = maker.int("stage_counter_similarity", 85);
        let stage_counter_new = maker.bool("stage_counter_new", false);
        let skill_delay = maker.int("skill_delay", 500);
        let master_skill_menu_delay = maker.int(
            "master_skill_menu_delay",
            MASTER_SKILL_MENU_DELAY_DEFAULT_MS,
        );
        let wait_multiplier = maker.int("wait_multiplier", 100);
        let wait_before_turn = maker.int("wait_before_turn", 500);
        let wait_before_cards = maker.int("wait_before_cards", 2000);
        let swipe_multiplier = maker.int("swipe_multiplier", 100);
        let stop_after_this_run = maker.bool("stop_after_this_run", false);
        PrefsCore {
            debug_mode,
            min_similarity,
            stage_counter_similarity,
            stage_counter_new,
            skill_delay,
            master_skill_menu_delay,
            wait_multiplier,
            wait_before_turn,
            wait_before_cards,
            swipe_multiplier,
            stop_after_this_run,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreferencesPlatformPrefs {
    debug_mode: bool,
    min_similarity: f64,
    wait_multiplier: f64,
    swipe_multiplier: f64,
}

impl PlatformPrefs for PreferencesPlatformPrefs {
    fn debug_mode(&self) -> bool {
        self.debug_mode
    }

    fn min_similarity(&self) -> f64 {
        self.min_similarity
    }

    fn wait_multiplier(&self) -> f64 {
        self.wait_multiplier
    }

    fn swipe_multiplier(&self) -> f64 {
        self.swipe_multiplier
    }
}

#[derive(Debug, Clone, Default)]
pub struct StopAfterThisRunSwitch(Arc<AtomicBool>);

impl StopAfterThisRunSwitch {
    pub fn new(value: bool) -> Self {
        Self(Arc::new(AtomicBool::new(value)))
    }

    pub fn get(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    pub fn set(&self, value: bool) {
        self.0.store(value, Ordering::SeqCst);
    }
}

pub struct Preferences {
    prefs: PrefsCore,
    game_server: Cell<GameServer>,
    selected_server_config_pref: PerServerConfigPrefs,
    stop_after_this_run: StopAfterThisRunSwitch,
    completed_runs: Cell<Option<i32>>,
    platform_prefs: PreferencesPlatformPrefs,
}

impl Preferences {
    pub fn new(
        prefs: PrefsCore,
        game_server: GameServer,
        selected_server_config_pref: PerServerConfigPrefs,
    ) -> Preferences {
        Preferences {
            prefs,
            game_server: Cell::new(game_server),
            selected_server_config_pref,
            stop_after_this_run: StopAfterThisRunSwitch::new(prefs.stop_after_this_run),
            completed_runs: Cell::new(None),
            platform_prefs: PreferencesPlatformPrefs {
                debug_mode: prefs.debug_mode,
                min_similarity: f64::from(prefs.min_similarity) / 100.0,
                wait_multiplier: f64::from(prefs.wait_multiplier) / 100.0,
                swipe_multiplier: f64::from(prefs.swipe_multiplier) / 100.0,
            },
        }
    }

    pub fn set_game_server(&self, game_server: GameServer) {
        self.game_server.set(game_server);
    }

    pub fn stop_after_this_run_switch(&self) -> StopAfterThisRunSwitch {
        self.stop_after_this_run.clone()
    }

    pub fn completed_runs(&self) -> Option<i32> {
        self.completed_runs.get()
    }
}

impl IPreferences for Preferences {
    fn game_server(&self) -> GameServer {
        self.game_server.get()
    }

    fn selected_server_config_pref(&self) -> &PerServerConfigPrefs {
        &self.selected_server_config_pref
    }

    fn skill_delay(&self) -> Duration {
        milliseconds(self.prefs.skill_delay)
    }

    fn master_skill_menu_delay(&self) -> Duration {
        master_skill_menu_delay_of(self.prefs.master_skill_menu_delay)
    }

    fn stop_after_this_run(&self) -> bool {
        self.stop_after_this_run.get()
    }

    fn set_stop_after_this_run(&self, value: bool) {
        self.stop_after_this_run.set(value);
    }

    fn stage_counter_similarity(&self) -> f64 {
        f64::from(self.prefs.stage_counter_similarity) / 100.0
    }

    fn stage_counter_new(&self) -> bool {
        self.prefs.stage_counter_new
    }

    fn wait_before_turn(&self) -> Duration {
        milliseconds(self.prefs.wait_before_turn)
    }

    fn wait_before_cards(&self) -> Duration {
        milliseconds(self.prefs.wait_before_cards)
    }

    fn platform_prefs(&self) -> &dyn PlatformPrefs {
        &self.platform_prefs
    }

    fn update_completed_runs(&self, runs: i32) {
        self.completed_runs.set(Some(runs));
    }
}
