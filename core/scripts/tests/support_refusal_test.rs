#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use scripts::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use scripts::enums::game_server_enum::{GameServer, GameServers, Jp};
use scripts::modules::unsupported_settings::{
    SupportedConfig, refuse_unsupported, refuse_unsupported_support,
};
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;

fn config_of(json: &str) -> BattleConfig {
    BattleConfig::from_store("", &BattleConfigFile::decode(json).unwrap())
}

fn refused(setting: UnsupportedSetting) -> Result<(), ExitReason> {
    Err(ExitReason::UnsupportedSetting(setting))
}

fn check_on(json: &str, server: GameServer) -> Result<(), ExitReason> {
    let config = config_of(json);
    let direct = refuse_unsupported_support(&config.support, server);
    assert_eq!(
        refuse_unsupported(&config, server),
        direct,
        "{server} {json}"
    );
    assert_eq!(
        SupportedConfig::check(&config, server).map(|_| ()),
        direct,
        "{server} {json}"
    );
    direct
}

fn check(json: &str) -> Result<(), ExitReason> {
    let direct = check_on(json, GameServer::Kr);
    for server in GameServers::VALUES {
        assert_eq!(check_on(json, server), direct, "{server} {json}");
    }
    direct
}

const SERVANT: &str = r#""support_pref_servant_list": ["Merlin"]"#;

#[test]
fn the_default_support_settings_are_accepted() {
    assert_eq!(check("{}"), Ok(()));
}

#[test]
fn the_append_skill_check_is_refused_only_when_it_acts() {
    assert_eq!(
        check(&format!(
            r#"{{"support_append_skill_check": true, "support_append_skill_max_3": true, {SERVANT}}}"#
        )),
        refused(UnsupportedSetting::SupportAppendSkills)
    );
    for max in 1..=5 {
        assert_eq!(
            check(&format!(
                r#"{{"support_append_skill_check": true, "support_append_skill_max_{max}": true, {SERVANT}}}"#
            )),
            refused(UnsupportedSetting::SupportAppendSkills),
            "{max}"
        );
    }
    assert_eq!(
        check(r#"{"support_append_skill_check": true, "support_append_skill_max_3": true}"#),
        Ok(())
    );
    assert_eq!(
        check(&format!(
            r#"{{"support_append_skill_check": true, {SERVANT}}}"#
        )),
        Ok(())
    );
    assert_eq!(
        check(&format!(
            r#"{{"support_append_skill_max_1": true, "support_append_skill_max_5": true, {SERVANT}}}"#
        )),
        Ok(())
    );
}

#[test]
fn score_62_is_refused_when_on() {
    assert_eq!(
        check(r#"{"support_score_62_check": true}"#),
        refused(UnsupportedSetting::SupportScore62)
    );
}

#[test]
fn grand_score_16_is_refused_only_on_the_servers_that_show_grand_scores() {
    let json = r#"{"support_grand_score_16_check": true}"#;
    let mut refused_on = Vec::new();
    for server in GameServers::VALUES {
        let result = check_on(json, server);
        if matches!(server, GameServer::Jp(_)) {
            assert_eq!(
                result,
                refused(UnsupportedSetting::SupportGrandScore16),
                "{server}"
            );
            refused_on.push(server);
        } else {
            assert_eq!(result, Ok(()), "{server}");
        }
    }
    assert_eq!(refused_on.len(), 2);
    assert_eq!(
        check_on(
            r#"{"support_grand_score_16_check": true, "support_mode": "First"}"#,
            GameServer::Jp(Jp::Original)
        ),
        Ok(())
    );
    let message =
        ExitReason::UnsupportedSetting(UnsupportedSetting::SupportGrandScore16).to_string();
    assert!(
        message.contains("support_grand_score_16_check"),
        "{message}"
    );
    assert!(message.contains("Jp"), "{message}");
}

#[test]
fn the_np_level_check_is_refused_by_its_effective_value() {
    assert_eq!(
        check(r#"{"support_np_level_check": true}"#),
        refused(UnsupportedSetting::SupportNpLevel)
    );
    assert_eq!(
        check(r#"{"support_np_level_check": true, "support_np_min_level": 2}"#),
        refused(UnsupportedSetting::SupportNpLevel)
    );
    assert_eq!(
        check(r#"{"support_np_level_check": true, "support_np_min_level": 1}"#),
        Ok(())
    );
    assert_eq!(check(r#"{"support_np_min_level": 4}"#), Ok(()));
}

#[test]
fn a_noble_phantasm_image_list_is_refused_when_not_empty() {
    let config = config_of(r#"{"support_pref_np_list": ["Excalibur"]}"#);
    assert_eq!(config.support.preferred_noble_phantasms.len(), 1);
    assert_eq!(
        check(r#"{"support_pref_np_list": ["Excalibur"]}"#),
        refused(UnsupportedSetting::SupportNoblePhantasms)
    );
    assert_eq!(check(r#"{"support_pref_np_list": []}"#), Ok(()));
}

#[test]
fn the_settings_are_accepted_when_preferred_selection_cannot_run() {
    let all = format!(
        r#""support_append_skill_check": true, "support_append_skill_max_1": true, {SERVANT}, "support_score_62_check": true, "support_grand_score_16_check": true, "support_np_level_check": true, "support_pref_np_list": ["Excalibur"]"#
    );
    for (mode, fallback, accepted) in [
        ("First", "Manual", true),
        ("Manual", "First", true),
        ("Manual", "Manual", true),
        ("First", "First", true),
        ("Preferred", "Manual", false),
        ("First", "Preferred", false),
        ("Manual", "Preferred", false),
    ] {
        let result = check(&format!(
            r#"{{"support_mode": "{mode}", "support_fallback": "{fallback}", {all}}}"#
        ));
        assert_eq!(result.is_ok(), accepted, "{mode} {fallback}");
    }
}

#[test]
fn each_refused_setting_names_its_key() {
    let grand = check_on(
        r#"{"support_grand_score_16_check": true}"#,
        GameServer::Jp(Jp::Original),
    )
    .unwrap_err();
    assert!(grand.to_string().contains("support_grand_score_16_check"));
    for (json, key) in [
        (
            format!(
                r#"{{"support_append_skill_check": true, "support_append_skill_max_2": true, {SERVANT}}}"#
            ),
            "support_append_skill_check",
        ),
        (
            r#"{"support_score_62_check": true}"#.to_string(),
            "support_score_62_check",
        ),
        (
            r#"{"support_np_level_check": true}"#.to_string(),
            "support_np_level_check",
        ),
        (
            r#"{"support_pref_np_list": ["Excalibur"]}"#.to_string(),
            "support_pref_np_list",
        ),
    ] {
        let error = check(&json).unwrap_err();
        assert!(error.to_string().contains(key), "{error}");
        match error {
            ExitReason::UnsupportedSetting(setting) => assert_eq!(setting.key(), key),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn the_battle_refusals_come_before_the_support_refusals() {
    let config =
        config_of(r#"{"command_start_mode": "CardCount", "support_score_62_check": true}"#);
    assert_eq!(
        refuse_unsupported(&config, GameServers::DEFAULT),
        refused(UnsupportedSetting::CardCountStart)
    );
}
