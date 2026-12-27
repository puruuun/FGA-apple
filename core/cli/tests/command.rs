#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use common::{Fixture, text};
use serde_json::json;

use std::process::Command;

#[test]
fn help_lists_offline_and_hardware_commands_without_starting_them() {
    let output = Command::new(env!("CARGO_BIN_EXE_cli"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for name in ["inspect", "replay", "battle", "--dry-run", "--live"] {
        assert!(help.contains(name), "missing {name}");
    }
}

#[test]
fn unknown_command_is_an_error() {
    let output = Command::new(env!("CARGO_BIN_EXE_cli"))
        .arg("unknown")
        .output()
        .unwrap();
    assert!(!output.status.success());
}

#[test]
fn version_remains_available() {
    for args in [vec![], vec!["--version"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_cli"))
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            env!("CARGO_PKG_VERSION")
        );
    }
}

#[test]
fn check_requires_a_positive_ce_limit_only_when_enabled() {
    let case = Fixture::new();
    for (enabled, limit, valid) in [
        (true, i32::MIN, false),
        (true, -1, false),
        (true, 0, false),
        (true, 1, true),
        (true, i32::MAX, true),
        (false, i32::MIN, true),
        (false, 0, true),
    ] {
        let config =
            json!({"perServer":{"should_limit_ces":enabled,"limit_ces":limit.to_string()}});
        let file = case.write("config.json", config.to_string());
        let output = case.run("check", &file, &[]);
        assert_eq!(
            output.status.success(),
            valid,
            "{enabled} {limit}: {}",
            text(&output)
        );
        if !valid {
            assert!(text(&output).contains("limit_ces must be positive"));
        }
    }
}

#[test]
fn check_accepts_the_host_config_and_all_servers_without_echoing_private_values() {
    let case = Fixture::new();
    for server in ["Kr", "Jp", "En", "Tw", "Cn", "En BFGO", "Jp BFGO"] {
        let config = json!({
            "server": server,
            "global": {"wait_multiplier": 150},
            "battleConfig": {"support_mode":"First", "name":"unpublished"},
            "perServer":{"should_limit_runs":true,"limit_runs":"2"}
        });
        let file = case.write("config.json", config.to_string());
        let output = case.run("check", &file, &[]);
        let msg = text(&output);
        assert!(output.status.success(), "{msg}");
        assert!(msg.contains(server) && msg.contains("runs=2"), "{msg}");
        assert!(!msg.contains("unpublished"));
    }
}

#[test]
fn exported_config_replaces_the_embedded_config_before_the_gate() {
    let case = Fixture::new();
    let config = case.write(
        "run.json",
        r#"{"server":"Kr","battleConfig":{"support_mode":"First"}}"#,
    );
    case.write("export.json", r#"{"command_start_mode":"CardCount"}"#);
    let rejected = case.run("check", &config, &["--fga=export.json"]);
    assert!(!rejected.status.success());
    assert!(text(&rejected).contains("command_start_mode"));
    assert!(case.run("check", &config, &[]).status.success());
}

#[test]
fn check_refuses_malformed_or_unsupported_settings_and_unknown_flags() {
    let case = Fixture::new();
    for invalid in [
        r#"{"server":"Unknown"}"#,
        r#"{"perServer":{"refill_resource_x":["Copper","SQ"]}}"#,
        r#"{"perServer":{"refill_resource_x":["Copper","typo"]}}"#,
        r#"{"perServer":{"refill_resource_x":["Copper"],"selected_apple":"Gold"}}"#,
        r#"{"perServer":{"refill_resource_x":["Copper"],"copperApple":"-1"}}"#,
        r#"{"perServer":{"should_limit_runs":true,"limit_runs":"0"}}"#,
        r#"{"perServer":{"should_limit_runs":true,"limit_runs":"one"}}"#,
        r#"{"perServer":{"quest_use_teapot":true}}"#,
        r#"{"global":{"wait_multiplier":0}}"#,
        r#"{"global":{"screenshot_bond":true}}"#,
        r#"{"global":{"wait_multiplier":"150"}}"#,
        r#"{"battleConfig":null}"#,
        r#"{"battleConfig":{"support_mode":true}}"#,
        r#"{"perServer":{"should_limit_runs":true,"should_limit_runs":false}}"#,
        r#"{"server":"unpublished","bad":true}"#,
        r#"{"server":"Kr","server":"En"}"#,
        "[]",
    ] {
        let file = case.write("config.json", invalid);
        let result = case.run("check", &file, &[]);
        assert!(!result.status.success(), "accepted {invalid}");
        assert!(!text(&result).contains("unpublished"));
    }
    let file = case.write("ok.json", "{}");
    for args in [
        vec!["--unexpected"],
        vec!["--live"],
        vec!["--fga=ok.json", "--fga=ok.json"],
    ] {
        assert!(!case.run("check", &file, &args).status.success());
    }
}

#[test]
fn offline_preflight_reports_copper_budget_without_enabling_input() {
    let case = Fixture::new();
    let config = case.write("run.json",
        r#"{"perServer":{"refill_resource_x":["Copper"],"selected_apple":"Copper","copperApple":"3"}}"#);
    let output = case.run("check", &config, &[]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(text(&output).contains("copper=3"));
    assert!(text(&output).contains("AP recovery is offline only"));
}

#[test]
fn check_explains_when_master_actions_in_an_export_require_offline_replay() {
    let case = Fixture::new();
    let file = case.write("config.json", r#"{"battleConfig":{"autoskill_cmd":"a1"}}"#);
    let export = case.write("skill.fga", r#"{"autoskill_cmd":"a1,#,x11"}"#);
    let base = case.run("check", &file, &[]);
    assert!(base.status.success());
    assert!(!text(&base).contains("offline only"));
    let result = case.run("check", &file, &[&format!("--fga={}", export.display())]);
    assert!(result.status.success(), "{}", text(&result));
    let output = text(&result);
    assert!(output.contains("master skills") && output.contains("offline only"));
    assert!(!output.contains("x11"));
}

#[test]
fn check_verifies_the_battle_parser_modes_and_gesture_durations() {
    let case = Fixture::new();
    for invalid in [
        r#"{"battleConfig":{"autoskill_cmd":"!unpublished!"}}"#,
        r#"{"battleConfig":{"command_start_mode":"CardCoun"}}"#,
        r#"{"battleConfig":{"support_mode":"Firstt"}}"#,
        r#"{"battleConfig":{"support_fallback":"Firstt"}}"#,
        r#"{"battleConfig":{"shuffle_cards":"NoEffectivee"}}"#,
        r#"{"global":{"swipe_duration":0}}"#,
        r#"{"global":{"click_duration":5000}}"#,
        r#"{"global":{"click_wait_time":-1}}"#,
    ] {
        let file = case.write("config.json", invalid);
        let result = case.run("check", &file, &[]);
        assert!(!result.status.success(), "accepted {invalid}");
        assert!(!text(&result).contains("unpublished"));
    }
}

#[test]
fn matching_thresholds_stay_in_the_original_fine_tuning_range() {
    let case = Fixture::new();
    for key in [
        "min_similarity",
        "stage_counter_similarity",
        "mlb_similarity",
    ] {
        for level in [0, 49, 50, 100, 101] {
            let input = case.write("cfg.json", json!({"global":{(key):level}}).to_string());
            assert_eq!(
                case.run("check", &input, &[]).status.success(),
                (50..=100).contains(&level),
                "{key} at {level}"
            );
        }
    }
}

#[test]
fn check_rejects_unknown_selections_before_defaults_hide_them() {
    let case = Fixture::new();
    for (key, config) in [
        (
            "autoskill_party",
            json!({"battleConfig":{"autoskill_party":"unpublished"}}),
        ),
        (
            "autoskill_support_class",
            json!({"battleConfig":{"autoskill_support_class":"unpublished"}}),
        ),
        (
            "battle_config_mat",
            json!({"battleConfig":{"battle_config_mat":["unpublished"]}}),
        ),
        (
            "selected_boost_item",
            json!({"global":{"selected_boost_item":"unpublished"}}),
        ),
    ] {
        let file = case.write("cfg.json", config.to_string());
        let output = case.run("check", &file, &[]);
        assert!(!output.status.success(), "{key}");
        assert!(text(&output).contains(key));
        assert!(!text(&output).contains("unpublished"));
    }
}

#[test]
fn check_validates_turns_only_when_the_server_uses_them() {
    let case = Fixture::new();
    for server in ["Kr", "Jp", "Jp BFGO", "En", "En BFGO", "Cn", "Tw"] {
        for (enabled, turns) in [
            (true, "unpublished"),
            (false, "unpublished"),
            (true, ""),
            (true, "0"),
        ] {
            let config = json!({"server":server,"battleConfig":{
                "turn_limit_retreat_enabled":enabled,"turn_limit_retreat_turns":turns
            }});
            let file = case.write("cfg.json", config.to_string());
            let output = case.run("check", &file, &[]);
            let invalid =
                enabled && turns == "unpublished" && matches!(server, "Kr" | "Jp" | "Jp BFGO");
            assert_eq!(
                output.status.success(),
                !invalid,
                "{server} enabled={enabled}"
            );
            assert!(!text(&output).contains("unpublished"));
        }
    }
}

#[test]
fn check_keeps_empty_and_default_selections() {
    let case = Fixture::new();
    for (class, boost) in [("", ""), ("None", "-1"), ("Saber", "-1")] {
        let config = json!({"global":{"selected_boost_item":boost},
            "battleConfig":{"autoskill_support_class":class,"battle_config_mat":[]}});
        let file = case.write("cfg.json", config.to_string());
        assert!(case.run("check", &file, &[]).status.success());
    }
}

#[test]
fn check_rejects_unreachable_selections_and_unapplied_global_keys() {
    let case = Fixture::new();
    for invalid in [
        json!({"battleConfig":{"autoskill_party":"15"}}),
        json!({"battleConfig":{"autoskill_party":"-2"}}),
        json!({"global":{"selected_boost_item":"4"}}),
        json!({"global":{"selected_boost_item":"-2"}}),
        json!({"global":{"stop_after_this_runn":true}}),
        json!({"global":{"stop_after_this_run":true}}),
        json!({"global":{"script_mode":"unpublished"}}),
    ] {
        let input = case.write("settings.json", invalid.to_string());
        let out = case.run("check", &input, &[]);
        assert!(!out.status.success(), "accepted {invalid}");
        assert!(!text(&out).contains("unpublished"));
    }
    for index in ["-1", "0", "14"] {
        let input = case.write(
            "settings.json",
            json!({"global":{"script_mode":"Battle","stop_after_this_run":false},
            "battleConfig":{"autoskill_party":index}})
            .to_string(),
        );
        assert!(case.run("check", &input, &[]).status.success());
    }
}
