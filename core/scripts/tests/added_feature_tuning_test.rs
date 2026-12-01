#![allow(
    clippy::panic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp
)]

use scripts::enums::game_server_enum::GameServer;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::prefs::i_added_feature_tuning::FeatureTuning;
use scripts::prefs::i_preferences::IPreferences;
use scripts::prefs::per_server_config_prefs::PerServerConfigPrefs;
use scripts::prefs::preferences::{Preferences, PrefsCore};

fn offset(similarity_offset_percent: i32) -> FeatureTuning {
    FeatureTuning {
        similarity_offset_percent,
        ..FeatureTuning::default()
    }
}

#[test]
fn similarity_offset_adds_clamps_and_preserves_the_original_nullable_default_argument() {
    assert_eq!(0.99, offset(5).similarity(0.98));
    assert_eq!(0.40, offset(-5).similarity(0.41));
    assert_eq!(0.88 + 0.03, offset(3).similarity(0.88));
    assert_eq!(0.88 - 0.03, offset(-3).similarity(0.88));
    assert_eq!(
        None,
        FeatureTuning::default()
            .default_similarity(|| panic!("Default must keep the matcher argument null"))
    );
    assert_eq!(Some(0.8 + 0.03), offset(3).default_similarity(|| 0.8));
}

#[test]
fn similarity_and_default_similarity_equal_kotlin_for_every_offset() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../testdata/traces/feature_tuning.txt");
    let text = std::fs::read_to_string(path).unwrap();
    let mut compared = 0;
    for line in text.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        let tuning = offset(fields[0].parse().unwrap());
        let base: f64 = fields[1].parse().unwrap();
        let similarity: f64 = fields[2].parse().unwrap();
        let default = match fields[3] {
            "null" => None,
            value => Some(value.parse::<f64>().unwrap().to_bits()),
        };
        assert_eq!(
            tuning.similarity(base).to_bits(),
            similarity.to_bits(),
            "{line}"
        );
        assert_eq!(
            tuning.default_similarity(|| base).map(f64::to_bits),
            default,
            "{line}"
        );
        compared += 1;
    }
    assert_eq!(compared, 147);
}

#[test]
fn the_support_similarity_offset_is_read_from_its_key() {
    let read = |json: &str| {
        let store = BattleConfigFile::decode_with(json, PrefsCore::pref_types()).unwrap();
        Preferences::new(
            PrefsCore::from_store(&store),
            GameServer::Kr,
            PerServerConfigPrefs::default(),
        )
        .support_tuning()
    };
    assert_eq!(read("{}"), offset(0));
    assert_eq!(
        read(r#"{"added_tuning_support_similarity": -3}"#),
        offset(-3)
    );
    assert_eq!(read(r#"{"added_tuning_weekly_similarity": -3}"#), offset(0));
}
