use std::time::Duration;

use automata::PlatformPrefs;

use super::i_added_feature_tuning::FeatureTuning;
use super::per_server_config_prefs::PerServerConfigPrefs;
use super::support_preferences_common::SupportPreferencesCommon;
use crate::enums::game_server_enum::GameServer;

pub trait IPreferences {
    fn game_server(&self) -> GameServer;

    fn selected_server_config_pref(&self) -> &PerServerConfigPrefs;

    fn skill_delay(&self) -> Duration;

    fn master_skill_menu_delay(&self) -> Duration;

    fn stop_after_this_run(&self) -> bool;

    fn set_stop_after_this_run(&self, value: bool);

    fn stage_counter_similarity(&self) -> f64;

    fn stage_counter_new(&self) -> bool;

    fn wait_before_turn(&self) -> Duration;

    fn wait_before_cards(&self) -> Duration;

    fn platform_prefs(&self) -> &dyn PlatformPrefs;

    fn update_completed_runs(&self, runs: i32);

    fn support(&self) -> SupportPreferencesCommon;

    fn support_tuning(&self) -> FeatureTuning;
}
