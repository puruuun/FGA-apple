#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use scripts::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use scripts::enums::game_server_enum::{GameServer, GameServers};
use scripts::enums::refill_resource_enum::RefillResourceEnum;
use scripts::modules::unsupported_settings::{SupportedRun, bond_tracking_enabled};
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::prefs::per_server_config_prefs::PerServerConfigPrefs;
use scripts::prefs::preferences::{Preferences, PrefsCore};

fn config_of(json: &str) -> BattleConfig {
    BattleConfig::from_store("", &BattleConfigFile::decode(json).unwrap())
}

fn prefs_of(global: &str, server: GameServer, per_server: PerServerConfigPrefs) -> Preferences {
    let store = BattleConfigFile::decode_with(global, PrefsCore::pref_types()).unwrap();
    Preferences::new(PrefsCore::from_store(&store), server, per_server)
}

fn refill(resources: &[RefillResourceEnum], selected: RefillResourceEnum) -> PerServerConfigPrefs {
    PerServerConfigPrefs {
        resources: resources.to_vec(),
        selected_apple: selected,
        copper_apple: 5,
        gold_apple: 5,
        rainbow_apple: 5,
        ..PerServerConfigPrefs::default()
    }
}

fn check(
    config: &str,
    global: &str,
    server: GameServer,
    per_server: PerServerConfigPrefs,
) -> Result<Option<i32>, ExitReason> {
    let config = config_of(config);
    let prefs = prefs_of(global, server, per_server);
    SupportedRun::check(&config, &prefs).map(|run| run.refill().copper_count())
}

fn plan_of(per_server: PerServerConfigPrefs) -> Result<Option<i32>, ExitReason> {
    check("{}", "{}", GameServer::Kr, per_server)
}

fn refused(setting: UnsupportedSetting) -> Result<Option<i32>, ExitReason> {
    Err(ExitReason::UnsupportedSetting(setting))
}

#[test]
fn the_default_configuration_is_accepted_on_every_server_with_refills_off() {
    for server in GameServers::VALUES {
        assert_eq!(
            check("{}", "{}", server, PerServerConfigPrefs::default()),
            Ok(None),
            "{server}"
        );
    }
}

#[test]
fn copper_alone_with_copper_selected_is_the_only_refill_accepted() {
    use RefillResourceEnum::*;
    let copper = plan_of(refill(&[Copper], Copper)).unwrap();
    assert_eq!(copper, Some(5));
    assert_eq!(plan_of(refill(&[], Gold)), Ok(None));
    assert_eq!(plan_of(refill(&[], SQ)), Ok(None));
    let resources_refused = Err(ExitReason::UnsupportedSetting(
        UnsupportedSetting::RefillResources,
    ));
    let selected_refused = Err(ExitReason::UnsupportedSetting(
        UnsupportedSetting::RefillSelectedApple,
    ));
    for selected in RefillResourceEnum::ENTRIES {
        for resources in [
            vec![Gold],
            vec![Copper, Gold],
            vec![Gold, Copper],
            vec![Copper, Copper],
            vec![SQ],
            vec![Bronze],
            vec![Silver],
            vec![Copper, Bronze, Silver, Gold, SQ],
        ] {
            assert_eq!(
                plan_of(refill(&resources, *selected)),
                resources_refused,
                "{resources:?} {selected:?}"
            );
        }
        if *selected != Copper {
            assert_eq!(
                plan_of(refill(&[Copper], *selected)),
                selected_refused,
                "{selected:?}"
            );
        }
    }
    for server in GameServers::VALUES {
        assert_eq!(
            check("{}", "{}", server, refill(&[Copper], Copper)),
            Ok(copper),
            "{server}"
        );
        assert_eq!(
            check("{}", "{}", server, refill(&[Copper, Gold], Copper)),
            refused(UnsupportedSetting::RefillResources),
            "{server}"
        );
        assert_eq!(
            check("{}", "{}", server, refill(&[Copper], Gold)),
            refused(UnsupportedSetting::RefillSelectedApple),
            "{server}"
        );
    }
}

#[test]
fn each_run_setting_is_refused_by_its_own_reason_and_names_its_key() {
    let none = PerServerConfigPrefs::default;
    let cases: Vec<(&str, &str, PerServerConfigPrefs, UnsupportedSetting, &str)> = vec![
        (
            "{}",
            r#"{"screenshot_drops": true}"#,
            none(),
            UnsupportedSetting::ScreenshotDrops,
            "screenshot_drops",
        ),
        (
            "{}",
            r#"{"screenshot_bond": true}"#,
            none(),
            UnsupportedSetting::ScreenshotBond,
            "screenshot_bond",
        ),
        (
            "{}",
            r#"{"selected_boost_item": "0"}"#,
            none(),
            UnsupportedSetting::BoostItem,
            "selected_boost_item",
        ),
        (
            "{}",
            r#"{"selected_boost_item": "2"}"#,
            none(),
            UnsupportedSetting::BoostItem,
            "selected_boost_item",
        ),
        (
            r#"{"bond_result_track": true}"#,
            "{}",
            none(),
            UnsupportedSetting::BondTracking,
            "bond_tracking_feature_enabled",
        ),
        (
            r#"{"battle_config_mat": ["Proof"]}"#,
            "{}",
            none(),
            UnsupportedSetting::Materials,
            "battle_config_mat",
        ),
        (
            "{}",
            "{}",
            PerServerConfigPrefs {
                should_limit_mats: true,
                ..PerServerConfigPrefs::default()
            },
            UnsupportedSetting::LimitMaterials,
            "should_limit_mats",
        ),
        (
            "{}",
            "{}",
            refill(&[RefillResourceEnum::Gold], RefillResourceEnum::Gold),
            UnsupportedSetting::RefillResources,
            "refill_resource_x",
        ),
        (
            "{}",
            "{}",
            refill(&[RefillResourceEnum::Copper], RefillResourceEnum::SQ),
            UnsupportedSetting::RefillSelectedApple,
            "selected_apple",
        ),
    ];
    for (config, global, per_server, setting, key) in cases {
        let result = check(config, global, GameServer::Kr, per_server);
        assert_eq!(result, refused(setting), "{config} {global}");
        assert_eq!(setting.key(), key);
        assert!(
            ExitReason::UnsupportedSetting(setting)
                .to_string()
                .contains(key)
        );
    }
}

#[test]
fn boost_item_values_outside_the_four_items_are_accepted_as_disabled() {
    for value in ["-1", "4", "-7", "x"] {
        assert_eq!(
            check(
                "{}",
                &format!(r#"{{"selected_boost_item": "{value}"}}"#),
                GameServer::Kr,
                PerServerConfigPrefs::default()
            ),
            Ok(None),
            "{value}"
        );
    }
}

#[test]
fn the_bond_tracking_refusal_equals_the_originals_enabled_flag() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/traces/bond_tracker_enabled.txt");
    let text = fs::read_to_string(path).unwrap();
    let mut lines = 0;
    let mut enabled_lines = 0;
    for line in text.lines() {
        let (server, rest) = line.split_once(" feature=").unwrap();
        let fields: Vec<&str> = rest.split(' ').collect();
        let feature = fields[0] == "true";
        let value = |key: &str| {
            fields
                .iter()
                .find_map(|f| f.strip_prefix(&format!("{key}=")))
                .unwrap()
                == "true"
        };
        let (track, stop, enabled) = (value("track"), value("stop"), value("enabled"));
        let server = GameServers::deserialize(server).unwrap();
        let config = config_of(&format!(
            r#"{{"bond_result_track": {track}, "bond_result_stop_on_max": {stop}}}"#
        ));
        let prefs = prefs_of(
            &format!(r#"{{"bond_tracking_feature_enabled": {feature}}}"#),
            server,
            PerServerConfigPrefs::default(),
        );
        assert_eq!(bond_tracking_enabled(&config, &prefs), enabled, "{line}");
        let result = SupportedRun::check(&config, &prefs).map(|run| run.refill().copper_count());
        let expected = if enabled {
            refused(UnsupportedSetting::BondTracking)
        } else {
            Ok(None)
        };
        assert_eq!(result, expected, "{line}");
        lines += 1;
        enabled_lines += usize::from(enabled);
    }
    assert_eq!(lines, GameServers::VALUES.len() * 8);
    assert_eq!(enabled_lines, 9);
}

#[test]
fn the_battle_refusals_come_before_the_run_refusals() {
    assert_eq!(
        check(
            r#"{"command_start_mode": "CardCount"}"#,
            r#"{"screenshot_drops": true}"#,
            GameServer::Kr,
            refill(&[RefillResourceEnum::Gold], RefillResourceEnum::Gold)
        ),
        refused(UnsupportedSetting::CardCountStart)
    );
    assert_eq!(
        check(
            "{}",
            r#"{"screenshot_drops": true}"#,
            GameServer::Kr,
            refill(&[RefillResourceEnum::Gold], RefillResourceEnum::Gold)
        ),
        refused(UnsupportedSetting::RefillResources)
    );
}

fn guard(
    resources: &[RefillResourceEnum],
    selected: RefillResourceEnum,
) -> Result<Option<i32>, ExitReason> {
    plan_of(PerServerConfigPrefs {
        resources: resources.to_vec(),
        selected_apple: selected,
        copper_apple: 5,
        gold_apple: 9,
        ..PerServerConfigPrefs::default()
    })
}

#[test]
fn empty_resources_proceed() {
    assert_eq!(guard(&[], RefillResourceEnum::Copper), Ok(None));
}

#[test]
fn copper_and_gold_is_refused() {
    assert_eq!(
        guard(
            &[RefillResourceEnum::Copper, RefillResourceEnum::Gold],
            RefillResourceEnum::Copper
        ),
        refused(UnsupportedSetting::RefillResources)
    );
}

#[test]
fn gold_alone_is_refused() {
    assert_eq!(
        guard(&[RefillResourceEnum::Gold], RefillResourceEnum::Gold),
        refused(UnsupportedSetting::RefillResources)
    );
}

#[test]
fn sq_alone_is_refused() {
    assert_eq!(
        guard(&[RefillResourceEnum::SQ], RefillResourceEnum::SQ),
        refused(UnsupportedSetting::RefillResources)
    );
}

#[test]
fn copper_resources_with_gold_selected_is_refused() {
    assert_eq!(
        guard(&[RefillResourceEnum::Copper], RefillResourceEnum::Gold),
        refused(UnsupportedSetting::RefillSelectedApple)
    );
}

#[test]
fn copper_with_copper_selected_proceeds_capped_at_the_copper_count() {
    assert_eq!(
        guard(&[RefillResourceEnum::Copper], RefillResourceEnum::Copper),
        Ok(Some(5))
    );
}

#[test]
fn a_negative_copper_count_is_accepted_while_refills_are_off() {
    let per_server = PerServerConfigPrefs {
        copper_apple: -1,
        ..PerServerConfigPrefs::default()
    };
    assert_eq!(plan_of(per_server.clone()), Ok(None));
    assert_eq!(
        plan_of(PerServerConfigPrefs {
            resources: vec![RefillResourceEnum::Copper],
            ..per_server
        }),
        refused(UnsupportedSetting::RefillCopperCount)
    );
}

#[test]
fn quest_item_use_is_refused_only_where_the_fork_would_act() {
    for server in GameServers::VALUES {
        let acts = matches!(server, GameServer::Kr | GameServer::Jp(_));
        for (teapot, storm_pod) in [(true, false), (false, true), (true, true)] {
            let per_server = PerServerConfigPrefs {
                use_teapot: teapot,
                use_storm_pod: storm_pod,
                ..PerServerConfigPrefs::default()
            };
            let expected = if acts {
                refused(UnsupportedSetting::QuestItemUse)
            } else {
                Ok(None)
            };
            assert_eq!(
                check("{}", "{}", server, per_server.clone()),
                expected,
                "{server} {teapot} {storm_pod}"
            );
            assert_eq!(
                check(
                    "{}",
                    r#"{"ignore_teapot_storm_pod_usage":true}"#,
                    server,
                    per_server
                ),
                Ok(None),
                "{server} ignored"
            );
        }
    }
}
