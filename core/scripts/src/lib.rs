#![forbid(unsafe_code)]

pub mod entrypoints {
    pub mod auto_battle;
}
pub mod enums;
pub mod fgo_automata_api;
pub mod fgo_game_area_manager;
pub mod i_image_loader;
pub mod i_script_messages;
pub mod image_loader;
pub mod images;
pub mod kotlin;
pub mod locations {
    pub mod api_battle_menu_finder;
    pub mod attack_screen_locations;
    pub mod battle_screen_locations;
    pub mod bond_locations;
    pub mod ce_enhance_locations;
    pub mod fp_locations;
    pub mod fp_sell_locations;
    pub mod game_area_calibration_locations;
    pub mod location_error;
    #[allow(clippy::module_inception)]
    pub mod locations;
    pub mod lottery_locations;
    pub mod master_locations;
    pub mod quest_item_locations;
    pub mod quest_panel_locations;
    pub mod script_area_transforms;
    pub mod servant_level_locations;
    pub mod skill_level_locations;
    pub mod support_np_layout;
    pub mod support_score_layout;
    pub mod support_screen_locations;
    pub mod support_skill_layout;
    pub mod weekly_route_locations;
}
pub mod models;
pub mod prefs;
pub mod modules {
    pub mod apply_brave_chains;
    pub mod auto_choose_target;
    pub mod auto_skill;
    pub mod battle;
    pub mod battle_execution;
    pub mod capture_battle_tracker;
    pub mod card;
    pub mod card_parser;
    pub mod card_swap_icon;
    pub mod caster;
    pub mod ce_drops_tracker;
    pub mod command_hand;
    pub mod command_start_gate;
    pub mod connection_retry;
    pub mod face_card_check_policy;
    pub mod face_card_grouping;
    pub mod face_card_priority;
    pub mod mission_popup_clear;
    pub mod party_selection;
    pub mod quest_item_reader;
    pub mod quest_items;
    pub mod quest_launch;
    pub mod refill;
    pub mod servant_tracker;
    pub mod shuffle_checker;
    pub mod shuffle_until;
    pub mod skill_level_flow;
    pub mod skill_spam;
    pub mod stage_tracker;
    pub mod support;
    pub mod support_class_picker;
    pub mod support_mode_decider;
    pub mod support_screen;
    pub mod support_screen_refresher;
    pub mod support_selection_loop;
    pub mod turn_limit_retreat;
    pub mod unsupported_settings;
    pub mod withdraw;
}
pub mod script_error;
pub mod script_log;
pub mod support_image_kind;
pub mod support_selection;

#[cfg(doctest)]
#[doc = include_str!("single_instance.md")]
pub struct SingleInstance;
