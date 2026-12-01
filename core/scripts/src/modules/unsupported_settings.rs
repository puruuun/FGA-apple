use super::turn_limit_retreat::TurnLimitRetreat;
use crate::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use crate::enums::command_start_mode::CommandStartMode;
use crate::enums::game_server_enum::GameServer;
use crate::enums::refill_resource_enum::RefillResourceEnum;
use crate::enums::support_selection_mode_enum::SupportSelectionModeEnum;
use crate::locations::locations::Locations;
use crate::models::boost_item::BoostItem;
use crate::prefs::battle_config::BattleConfig;
use crate::prefs::i_preferences::IPreferences;
use crate::prefs::per_server_config_prefs::PerServerConfigPrefs;
use crate::prefs::support_preferences::SupportPreferences;
use crate::support_selection::support_score_selection::SupportScoreSelection;
use automata::Location;

pub fn refuse_card_count_start(config: &BattleConfig) -> Result<(), ExitReason> {
    if config.command_start_mode == CommandStartMode::CardCount {
        return Err(ExitReason::UnsupportedSetting(
            UnsupportedSetting::CardCountStart,
        ));
    }
    Ok(())
}

pub fn refuse_turn_limit_retreat(
    config: &BattleConfig,
    game_server: GameServer,
) -> Result<(), ExitReason> {
    let retreat = TurnLimitRetreat::new(config, game_server);
    if retreat.is_enabled() && retreat.limit_turns() >= 1 {
        return Err(ExitReason::UnsupportedSetting(
            UnsupportedSetting::TurnLimitRetreat,
        ));
    }
    Ok(())
}

pub fn refuse_unsupported_support(
    support: &SupportPreferences,
    game_server: GameServer,
) -> Result<(), ExitReason> {
    let preferred_reachable = support.selection_mode == SupportSelectionModeEnum::Preferred
        || support.fallback_to == SupportSelectionModeEnum::Preferred;
    if !preferred_reachable {
        return Ok(());
    }
    refuse_preferred_features(support, game_server)
}

pub fn refuse_preferred_features(
    support: &SupportPreferences,
    game_server: GameServer,
) -> Result<(), ExitReason> {
    let refuse = |setting| Err(ExitReason::UnsupportedSetting(setting));
    let append_enabled = support.append_skill_check
        && !support.preferred_servants.is_empty()
        && support.append_skills_max.iter().take(5).any(|max| *max);
    if append_enabled {
        return refuse(UnsupportedSetting::SupportAppendSkills);
    }
    if support.score62_check {
        return refuse(UnsupportedSetting::SupportScore62);
    }
    if support.grand_score16_check && SupportScoreSelection::shows_grand_score(game_server) {
        return refuse(UnsupportedSetting::SupportGrandScore16);
    }
    if support.np_level_check {
        return refuse(UnsupportedSetting::SupportNpLevel);
    }
    if !support.preferred_noble_phantasms.is_empty() {
        return refuse(UnsupportedSetting::SupportNoblePhantasms);
    }
    Ok(())
}

pub fn refuse_unsupported(
    config: &BattleConfig,
    game_server: GameServer,
) -> Result<(), ExitReason> {
    refuse_card_count_start(config)?;
    refuse_turn_limit_retreat(config, game_server)?;
    refuse_unsupported_support(&config.support, game_server)
}

#[derive(Debug, Clone, Copy)]
pub struct SupportedConfig<'c> {
    config: &'c BattleConfig,
    game_server: GameServer,
}

impl<'c> SupportedConfig<'c> {
    pub fn check(config: &'c BattleConfig, game_server: GameServer) -> Result<Self, ExitReason> {
        refuse_unsupported(config, game_server)?;
        Ok(Self {
            config,
            game_server,
        })
    }

    pub fn config(&self) -> &'c BattleConfig {
        self.config
    }

    pub fn game_server(&self) -> GameServer {
        self.game_server
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct CopperRefill {
    count: i32,
}

impl CopperRefill {
    pub fn count(&self) -> i32 {
        self.count
    }

    pub(crate) fn locations(&self, locations: &Locations<'_>) -> Vec<Location> {
        locations.locate_refill_resource(RefillResourceEnum::Copper)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct RefillPlan {
    copper: Option<CopperRefill>,
}

impl RefillPlan {
    pub fn copper(&self) -> Option<&CopperRefill> {
        self.copper.as_ref()
    }

    pub fn copper_count(&self) -> Option<i32> {
        self.copper.as_ref().map(CopperRefill::count)
    }
}

fn refill_plan(per_server: &PerServerConfigPrefs) -> Result<RefillPlan, ExitReason> {
    if per_server.resources.is_empty() {
        return Ok(RefillPlan { copper: None });
    }
    if per_server.resources != [RefillResourceEnum::Copper] {
        return Err(ExitReason::UnsupportedSetting(
            UnsupportedSetting::RefillResources,
        ));
    }
    if per_server.selected_apple != RefillResourceEnum::Copper {
        return Err(ExitReason::UnsupportedSetting(
            UnsupportedSetting::RefillSelectedApple,
        ));
    }
    Ok(RefillPlan {
        copper: Some(CopperRefill {
            count: per_server.copper_apple,
        }),
    })
}

#[derive(Debug, PartialEq, Eq)]
pub struct QuestItemsPlan {
    keep_off: bool,
}

impl QuestItemsPlan {
    pub fn keeps_items_off(&self) -> bool {
        self.keep_off
    }
}

pub fn quest_items_active(prefs: &dyn IPreferences) -> bool {
    !prefs.ignore_quest_item_usage()
        && matches!(prefs.game_server(), GameServer::Kr | GameServer::Jp(_))
}

fn quest_items_plan(prefs: &dyn IPreferences) -> Result<QuestItemsPlan, ExitReason> {
    if !quest_items_active(prefs) {
        return Ok(QuestItemsPlan { keep_off: false });
    }
    let per_server = prefs.selected_server_config_pref();
    if per_server.use_teapot || per_server.use_storm_pod {
        return Err(ExitReason::UnsupportedSetting(
            UnsupportedSetting::QuestItemUse,
        ));
    }
    Ok(QuestItemsPlan { keep_off: true })
}

pub fn bond_tracking_enabled(config: &BattleConfig, prefs: &dyn IPreferences) -> bool {
    prefs.bond_tracking_feature_enabled()
        && (config.stop_on_bond_max || config.track_bond)
        && matches!(prefs.game_server(), GameServer::Kr | GameServer::Jp(_))
}

fn refuse_unsupported_run(
    config: &BattleConfig,
    prefs: &dyn IPreferences,
) -> Result<(RefillPlan, QuestItemsPlan), ExitReason> {
    let refuse = |setting| Err(ExitReason::UnsupportedSetting(setting));
    let plan = refill_plan(prefs.selected_server_config_pref())?;
    let quest_items = quest_items_plan(prefs)?;
    if prefs.screenshot_drops() {
        return refuse(UnsupportedSetting::ScreenshotDrops);
    }
    if prefs.screenshot_bond() {
        return refuse(UnsupportedSetting::ScreenshotBond);
    }
    if BoostItem::of(prefs.boost_item_selection_mode()) != BoostItem::Disabled {
        return refuse(UnsupportedSetting::BoostItem);
    }
    if bond_tracking_enabled(config, prefs) {
        return refuse(UnsupportedSetting::BondTracking);
    }
    if !config.materials.is_empty() {
        return refuse(UnsupportedSetting::Materials);
    }
    if prefs.selected_server_config_pref().should_limit_mats {
        return refuse(UnsupportedSetting::LimitMaterials);
    }
    Ok((plan, quest_items))
}

#[derive(Debug)]
pub struct RunParts<'c> {
    pub supported: SupportedConfig<'c>,
    pub refill: RefillPlan,
    pub quest_items: QuestItemsPlan,
}

#[derive(Debug)]
pub struct SupportedRun<'c> {
    supported: SupportedConfig<'c>,
    refill: RefillPlan,
    quest_items: QuestItemsPlan,
}

impl<'c> SupportedRun<'c> {
    pub fn check(config: &'c BattleConfig, prefs: &dyn IPreferences) -> Result<Self, ExitReason> {
        let supported = SupportedConfig::check(config, prefs.game_server())?;
        let (refill, quest_items) = refuse_unsupported_run(config, prefs)?;
        Ok(Self {
            supported,
            refill,
            quest_items,
        })
    }

    pub fn supported(&self) -> SupportedConfig<'c> {
        self.supported
    }

    pub fn refill(&self) -> &RefillPlan {
        &self.refill
    }

    pub fn quest_items(&self) -> &QuestItemsPlan {
        &self.quest_items
    }

    pub fn into_parts(self) -> RunParts<'c> {
        RunParts {
            supported: self.supported,
            refill: self.refill,
            quest_items: self.quest_items,
        }
    }
}
