#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;
use std::time::Duration;

use scripts::enums::game_server_enum::GameServer;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::prefs::i_preferences::IPreferences;
use scripts::prefs::per_server_config_prefs::PerServerConfigPrefs;
use scripts::prefs::preferences::{Preferences, PrefsCore};
use serde_json::Value;

fn cases() -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../host/src/test/resources/prefs/global_cases.json");
    let text =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    match serde_json::from_str(&text).unwrap() {
        Value::Array(items) => items,
        other => panic!("not an array: {other}"),
    }
}

fn millis(duration: Duration) -> Value {
    Value::from(u64::try_from(duration.as_millis()).unwrap())
}

fn read(stored: &Value) -> Result<Preferences, String> {
    let store = BattleConfigFile::decode_with(&stored.to_string(), PrefsCore::pref_types())
        .map_err(|e| e.to_string())?;
    Ok(Preferences::new(
        PrefsCore::from_store(&store),
        GameServer::Kr,
        PerServerConfigPrefs::default(),
    ))
}

#[test]
fn every_case_reads_the_battle_keys_like_the_original() {
    let cases = cases();
    assert_eq!(cases.len(), 21);
    let mut compared = 0;
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let stored = &case["stored"];
        let refused = case["refused"].as_bool().unwrap();
        let touches_schema = stored
            .as_object()
            .unwrap()
            .keys()
            .any(|key| PrefsCore::pref_types().contains_key(key));
        let result = read(stored);
        if refused {
            assert_eq!(result.is_err(), touches_schema, "{name}");
            continue;
        }
        let prefs = result.unwrap_or_else(|e| panic!("{name}: {e}"));
        let expected = &case["expected"];
        let platform = prefs.platform_prefs();
        let actual = [
            ("skillDelay", millis(prefs.skill_delay())),
            (
                "masterSkillMenuDelay",
                millis(prefs.master_skill_menu_delay()),
            ),
            ("stopAfterThisRun", Value::from(prefs.stop_after_this_run())),
            (
                "stageCounterSimilarity",
                Value::from(prefs.stage_counter_similarity()),
            ),
            ("stageCounterNew", Value::from(prefs.stage_counter_new())),
            ("waitBeforeTurn", millis(prefs.wait_before_turn())),
            ("waitBeforeCards", millis(prefs.wait_before_cards())),
            ("debugMode", Value::from(platform.debug_mode())),
            ("minSimilarity", Value::from(platform.min_similarity())),
            ("waitMultiplier", Value::from(platform.wait_multiplier())),
            ("swipeMultiplier", Value::from(platform.swipe_multiplier())),
            ("mlbSimilarity", Value::from(prefs.support().mlb_similarity)),
            (
                "swipesPerUpdate",
                Value::from(prefs.support().swipes_per_update),
            ),
            ("maxUpdates", Value::from(prefs.support().max_updates)),
            ("storySkip", Value::from(prefs.story_skip())),
            ("stopOnCEGet", Value::from(prefs.stop_on_ce_get())),
            (
                "stopOnFirstClearRewards",
                Value::from(prefs.stop_on_first_clear_rewards()),
            ),
            (
                "boostItemSelectionMode",
                Value::from(prefs.boost_item_selection_mode()),
            ),
            ("screenshotDrops", Value::from(prefs.screenshot_drops())),
            ("screenshotBond", Value::from(prefs.screenshot_bond())),
            (
                "missionPopupClear",
                Value::from(prefs.mission_popup_clear()),
            ),
            (
                "missionPopupClearDuration",
                millis(prefs.mission_popup_clear_duration()),
            ),
            (
                "bondTrackingFeatureEnabled",
                Value::from(prefs.bond_tracking_feature_enabled()),
            ),
            (
                "ignoreQuestItemUsage",
                Value::from(prefs.ignore_quest_item_usage()),
            ),
        ];
        for (key, value) in actual {
            let wanted = &expected[key];
            let same = match (wanted.as_f64(), value.as_f64()) {
                (Some(a), Some(b)) => a == b,
                _ => *wanted == value,
            };
            assert!(same, "{name}.{key}: expected {wanted}, got {value}");
        }
        compared += 1;
    }
    assert_eq!(compared, 16);
}

#[test]
fn stop_after_this_run_and_completed_runs_are_shared_state() {
    let prefs = read(&serde_json::json!({"stop_after_this_run": true})).unwrap();
    assert!(prefs.stop_after_this_run());
    prefs.set_stop_after_this_run(false);
    assert!(!prefs.stop_after_this_run());
    assert_eq!(prefs.completed_runs(), None);
    prefs.update_completed_runs(4);
    assert_eq!(prefs.completed_runs(), Some(4));
}
