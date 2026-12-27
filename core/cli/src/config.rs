use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use crate::live::Timing;
use automata::kotlin_duration::{times, to_delay_millis};
use scripts::entrypoints::auto_battle::ExitReason;
use scripts::enums::command_start_mode::CommandStartMode;
use scripts::enums::game_server_enum::GameServers;
use scripts::enums::material_enum::MaterialEnum;
use scripts::enums::refill_resource_enum::RefillResourceEnum;
use scripts::enums::shuffle_cards_enum::ShuffleCardsEnum;
use scripts::enums::support_class::SupportClass;
use scripts::enums::support_selection_mode_enum::SupportSelectionModeEnum;
use scripts::kotlin::to_int;
use scripts::models::auto_skill_action::AutoSkillAction;
use scripts::modules::battle_execution::BattleExecution;
use scripts::modules::turn_limit_retreat::TurnLimitRetreat;
use scripts::modules::unsupported_settings::SupportedRun;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::prefs::i_preferences::IPreferences;
use scripts::prefs::per_server_config_prefs::PerServerConfigPrefs;
use scripts::prefs::pref_maker::{PrefStore, PrefType};
use scripts::prefs::preferences::{Preferences, PrefsCore};
use scripts::script_error::ScriptError;
use serde::de::{DeserializeOwned, Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

type Object = Map<String, Value>;
const MAX_CONFIG_BYTES: u64 = 4 * 1024 * 1024;

pub fn open_config(path: &Path) -> Result<File, String> {
    if !path.is_file() {
        return Err("configuration file unavailable".into());
    }
    File::open(path).map_err(|_| "cannot open configuration file".to_string())
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    parse_config(&open_config(path)?)
}

pub fn parse_config<T: DeserializeOwned>(file: &File) -> Result<T, String> {
    if !file
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= MAX_CONFIG_BYTES)
    {
        return Err("expected a regular configuration file up to 4 MiB".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read configuration file")?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err("configuration too large".into());
    }
    if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return Err("expected a JSON object for configuration".into());
    }
    serde_json::from_slice(&bytes).map_err(|e| {
        format!(
            "invalid configuration at line {}, column {}",
            e.line(),
            e.column()
        )
    })
}

// A repeated flat preference key would silently replace a resource or limit.
pub fn unique_object<'de, D: Deserializer<'de>>(d: D) -> Result<Object, D::Error> {
    struct Entries;
    impl<'de> Visitor<'de> for Entries {
        type Value = Object;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an object with unique keys")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut input: M) -> Result<Object, M::Error> {
            let mut map = Object::new();
            while let Some((key, value)) = input.next_entry::<String, Value>()? {
                if map.insert(key, value).is_some() {
                    return Err(M::Error::custom("duplicate setting"));
                }
            }
            Ok(map)
        }
    }
    d.deserialize_map(Entries)
}

#[derive(Deserialize)]
struct Export(#[serde(deserialize_with = "unique_object")] Object);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileConfig {
    #[serde(default, deserialize_with = "explicit_server")]
    server: Option<String>,
    #[serde(default, deserialize_with = "unique_object")]
    global: Object,
    #[serde(default, deserialize_with = "unique_object")]
    per_server: Object,
    #[serde(default, deserialize_with = "unique_object")]
    battle_config: Object,
}

fn explicit_server<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

pub struct Settings {
    pub prefs: Preferences,
    pub battle: BattleConfig,
    pub timing: Timing,
}

impl FileConfig {
    pub fn load(path: &Path, export: Option<&Path>) -> Result<Self, String> {
        let mut file: Self = read_json(path)?;
        if let Some(file_name) = export {
            file.battle_config = read_json::<Export>(file_name)?.0;
        }
        Ok(file)
    }

    pub fn for_recording(mut self, server: &str, battle: &Value) -> Result<Self, String> {
        let recorded = GameServers::deserialize(server).ok_or("unknown recorded server")?;
        if let Some(name) = &self.server {
            let requested = GameServers::deserialize(name).ok_or("unknown configured server")?;
            // Version 1 stored gameServer.simple, including for BetterFGO.
            if requested.simple() != recorded.simple()
                || (recorded.better_fgo() && recorded != requested)
            {
                return Err("recording and configuration use different servers".into());
            }
        } else {
            self.server = Some(server.to_owned());
        }
        self.battle_config = battle
            .as_object()
            .ok_or("invalid recorded battle configuration")?
            .clone();
        Ok(self)
    }

    pub fn decode(self) -> Result<Settings, String> {
        let server = GameServers::deserialize(self.server.as_deref().unwrap_or("Kr"))
            .ok_or("unknown game server")?;
        // Global settings are supplied in the host profile, never by a .fga export.
        // Refuse unrecognized keys so a misspelled stop condition cannot be ignored.
        if self.global.keys().any(|key| {
            !PrefsCore::pref_types().contains_key(key)
                && !matches!(
                    key.as_str(),
                    "click_duration"
                        | "click_wait_time"
                        | "swipe_duration"
                        | "swipe_wait_time"
                        | "script_mode"
                )
        }) {
            return Err("unknown global setting".into());
        }
        if self
            .global
            .get("script_mode")
            .is_some_and(|mode| mode != "Battle")
        {
            return Err("only Battle script_mode is supported".into());
        }
        let prefs = PrefsCore::from_store(&decode_prefs(
            &self.global,
            PrefsCore::pref_types(),
            "global",
        )?);
        // Battle::new resets this runtime switch. Require an explicit run limit instead.
        if prefs.stop_after_this_run {
            return Err(
                "stop_after_this_run is a runtime switch. Use should_limit_runs and limit_runs"
                    .into(),
            );
        }
        if prefs.wait_multiplier <= 0 || prefs.swipe_multiplier <= 0 {
            return Err("wait_multiplier and swipe_multiplier must be positive".into());
        }
        // Same limits as FineTuneSettingsViewModel.kt in the pinned Android app.
        if [
            prefs.min_similarity,
            prefs.mlb_similarity,
            prefs.stage_counter_similarity,
        ]
        .iter()
        .any(|value| !(50..=100).contains(value))
        {
            return Err("matching thresholds must be in 50..=100".into());
        }
        let per_server = decode_server(&self.per_server)?;
        for key in [
            "support_mode",
            "support_fallback",
            "command_start_mode",
            "shuffle_cards",
            "autoskill_support_class",
        ] {
            if let Some(value) = self.battle_config.get(key) {
                let name = value.as_str().ok_or("invalid battle mode")?;
                let known = match key {
                    "command_start_mode" => CommandStartMode::from_name(name).is_some(),
                    "shuffle_cards" => ShuffleCardsEnum::from_name(name).is_some(),
                    "autoskill_support_class" => {
                        name.is_empty() || SupportClass::from_name(name).is_some()
                    }
                    _ => SupportSelectionModeEnum::from_name(name).is_some(),
                };
                if !known {
                    return Err(format!("unknown {key}"));
                }
            }
        }
        let battle = BattleConfig::from_store(
            "host",
            &decode_prefs(
                &self.battle_config,
                BattleConfig::pref_types(),
                "battleConfig",
            )?,
        );
        // PrefMaker falls back to defaults for malformed strings and drops unknown materials.
        check_integer(&self.global, "selected_boost_item")?;
        check_integer(&self.battle_config, "autoskill_party")?;
        // BoostItem::of and Locations::party_selection_array define these indices.
        if !(-1..=3).contains(&prefs.boost_item_selection_mode) {
            return Err("invalid selected_boost_item index".into());
        }
        if !(-1..=14).contains(&battle.party) {
            return Err("invalid autoskill_party index".into());
        }
        let retreat = TurnLimitRetreat::new(&battle, server);
        if retreat.is_enabled() && retreat.is_supported_server() {
            check_integer(&self.battle_config, "turn_limit_retreat_turns")?;
        }
        if let Some(Value::Array(items)) = self.battle_config.get("battle_config_mat")
            && items
                .iter()
                .any(|v| v.as_str().and_then(MaterialEnum::from_name).is_none())
        {
            return Err("unknown battle_config_mat".into());
        }
        let prefs = Preferences::new(prefs, server, per_server);
        Ok(Settings {
            timing: timing(&self.global, &prefs)?,
            prefs,
            battle,
        })
    }
}

fn check_integer(values: &Object, key: &str) -> Result<(), String> {
    if let Some(Value::String(text)) = values.get(key)
        && !text.is_empty()
        && to_int(text).is_err()
    {
        return Err(format!("invalid {key}"));
    }
    Ok(())
}

fn decode_prefs(
    values: &Object,
    schema: &BTreeMap<String, PrefType>,
    section: &str,
) -> Result<PrefStore, String> {
    if values
        .iter()
        .any(|(key, v)| schema.contains_key(key) && (v.is_null() || v.is_object()))
    {
        return Err(format!("invalid {section} preference type"));
    }
    BattleConfigFile::decode_with(&Value::Object(values.clone()).to_string(), schema)
        .map_err(|_| format!("invalid {section} preference type"))
}

fn decode_server(values: &Object) -> Result<PerServerConfigPrefs, String> {
    let mut prefs = PerServerConfigPrefs::default();
    for (key, v) in values {
        let invalid = || "invalid perServer setting".to_string();
        let flag = || v.as_bool().ok_or_else(invalid);
        let number = || {
            v.as_str()
                .and_then(|s| s.parse::<i32>().ok())
                .ok_or_else(invalid)
        };
        let resource = |v: &Value| {
            v.as_str()
                .and_then(RefillResourceEnum::from_name)
                .ok_or("unknown AP refill resource")
        };
        match key.as_str() {
            "autoskill_selected" => {}
            "rainbowApple" => prefs.rainbow_apple = number()?,
            "goldApple" => prefs.gold_apple = number()?,
            "silverApple" => prefs.silver_apple = number()?,
            "blueApple" => prefs.blue_apple = number()?,
            "copperApple" => prefs.copper_apple = number()?,
            "wait_for_ap_regeneration" => prefs.wait_for_ap_regen = flag()?,
            "quest_use_storm_pod" => prefs.use_storm_pod = flag()?,
            "quest_use_teapot" => prefs.use_teapot = flag()?,
            "selected_apple" => prefs.selected_apple = resource(v)?,
            "refill_resource_x" => {
                for raw in v.as_array().ok_or_else(invalid)? {
                    let item = resource(raw)?;
                    if !prefs.resources.contains(&item) {
                        prefs.resources.push(item);
                    }
                }
            }
            "should_limit_runs" => prefs.should_limit_runs = flag()?,
            "limit_runs" => prefs.limit_runs = number()?,
            "should_limit_mats" => prefs.should_limit_mats = flag()?,
            "limit_mats" => prefs.limit_mats = number()?,
            "should_limit_ces" => prefs.should_limit_ces = flag()?,
            "limit_ces" => prefs.limit_ces = number()?,
            _ => return Err("unknown perServer setting".into()),
        }
    }
    if prefs.should_limit_runs && prefs.limit_runs <= 0 {
        return Err("limit_runs must be positive".into());
    }
    if prefs.should_limit_ces && prefs.limit_ces <= 0 {
        return Err("limit_ces must be positive".into());
    }
    Ok(prefs)
}

fn timing(global: &Object, prefs: &Preferences) -> Result<Timing, String> {
    let ms = |key: &str, default: u64| match global.get(key) {
        Some(value) => value
            .as_u64()
            .filter(|v| *v <= 60_000)
            .ok_or_else(|| format!("invalid {key}")),
        None => Ok(default),
    };
    let scale = prefs.platform_prefs().wait_multiplier();
    let wait = |n| {
        times(Duration::from_millis(n), scale)
            .map(to_delay_millis)
            .map_err(|_| "invalid gesture wait")
    };
    let defaults = Timing::default();
    let click_hold_ms = ms("click_duration", defaults.click_hold_ms)?;
    let swipe_ms = ms("swipe_duration", defaults.swipe_ms)?;
    if click_hold_ms >= 5000 || swipe_ms == 0 {
        return Err("gesture duration outside board timeout".into());
    }
    Ok(Timing {
        click_hold_ms,
        click_wait_ms: wait(ms("click_wait_time", defaults.click_wait_ms)?)?,
        swipe_ms,
        swipe_wait_ms: wait(ms("swipe_wait_time", defaults.swipe_wait_ms)?)?,
    })
}

pub fn initialization_error(error: ScriptError) -> String {
    match error {
        ScriptError::BattleExit(ExitReason::SkillCommandParseError(_)) => "invalid skill command",
        ScriptError::BattleExit(ExitReason::CardPriorityParseError(_)) => "invalid card priority",
        ScriptError::BattleExit(_) => "battle initialization failed",
        ScriptError::Location(_) => "invalid battle locations",
        ScriptError::Model(_) => "invalid battle configuration",
        ScriptError::Automata(_) => "automation initialization failed",
    }
    .to_owned()
}

impl Settings {
    fn preflight(&self) -> Result<(SupportedRun<'_>, BattleExecution), String> {
        let run =
            SupportedRun::check(&self.battle, &self.prefs).map_err(|reason| match reason {
                ExitReason::UnsupportedSetting(setting) => {
                    format!("unsupported setting: {}", setting.key())
                }
                _ => "unsupported battle settings".to_owned(),
            })?;
        // Battle::new uses this parser. Fail before constructing any transport.
        let execution = BattleExecution::new(&self.battle).map_err(initialization_error)?;
        Ok((run, execution))
    }

    pub fn checked(&self) -> Result<SupportedRun<'_>, String> {
        self.preflight().map(|(run, _)| run)
    }

    fn offline_reason(
        &self,
        run: &SupportedRun<'_>,
        execution: &BattleExecution,
    ) -> Option<&'static str> {
        // The host has no visual evidence for the resource on the final confirmation.
        if run.refill().copper_count().is_some()
            || self.prefs.selected_server_config_pref().wait_for_ap_regen
        {
            return Some(
                "AP recovery is offline only. Disable refill resources and AP waiting for battle",
            );
        }
        // A timed delay cannot prove that the master menu or party swap dialog is open.
        // Battle::shuffle_cards also casts master skill C for these two shuffle modes.
        let shuffle = matches!(
            execution.shuffle_cards,
            ShuffleCardsEnum::NoEffective | ShuffleCardsEnum::NoNPMatching
        );
        let command = &execution.active().skill_command;
        let scripted = command.stages().iter().flatten().flatten().any(|action| {
            matches!(
                action,
                AutoSkillAction::MasterSkill(_) | AutoSkillAction::OrderChange(_)
            )
        });
        (shuffle || scripted)
            .then_some("master skills, order change and master skill shuffles are offline only")
    }

    pub fn check_summary(&self) -> Result<String, String> {
        let (run, execution) = self.preflight()?;
        let summary = self.summary(&run);
        Ok(match self.offline_reason(&run, &execution) {
            Some(reason) => format!("{summary}\n{reason}"),
            None => summary,
        })
    }

    pub fn checked_for_session(&self) -> Result<SupportedRun<'_>, String> {
        let (run, execution) = self.preflight()?;
        if let Some(reason) = self.offline_reason(&run, &execution) {
            return Err(reason.into());
        }
        Ok(run)
    }

    pub fn summary(&self, run: &SupportedRun<'_>) -> String {
        let server = self.prefs.selected_server_config_pref();
        let limit = if server.should_limit_runs {
            server.limit_runs.to_string()
        } else {
            "unlimited".to_owned()
        };
        format!(
            "server={} runs={limit} copper={}",
            self.prefs.game_server(),
            run.refill().copper_count().unwrap_or(0)
        )
    }
}
