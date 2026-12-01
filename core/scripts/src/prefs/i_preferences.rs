use std::time::Duration;

use automata::PlatformPrefs;

use super::i_added_feature_tuning::{FeatureTuning, QuestTuning};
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

    fn story_skip(&self) -> bool;

    fn stop_on_ce_get(&self) -> bool;

    fn stop_on_first_clear_rewards(&self) -> bool;

    fn boost_item_selection_mode(&self) -> i32;

    fn screenshot_drops(&self) -> bool;

    fn screenshot_bond(&self) -> bool;

    fn mission_popup_clear(&self) -> bool;

    fn mission_popup_clear_duration(&self) -> Duration;

    fn bond_tracking_feature_enabled(&self) -> bool;

    fn ignore_quest_item_usage(&self) -> bool;

    fn quest_tuning(&self) -> QuestTuning;
}
