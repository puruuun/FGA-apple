use std::fmt;
use std::time::Duration;

use automata::{AutomataApi, AutomataResult};

use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::modules::shuffle_until::ShuffleEndReason;

pub fn is_in_support<A: AutomataApi>(fgo: &FgoAutomataApi<'_, A>) -> AutomataResult<bool> {
    let image = fgo.images.get(Images::SupportScreen, None)?;
    fgo.api.exists(
        fgo.locations.support.screen_check_region,
        &image,
        Duration::ZERO,
        Some(0.85),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitReason {
    LimitRuns(i32),
    DirectCardsUnavailable(String),
    SkillCommandParseError(String),
    CardPriorityParseError(String),
    StopAfterThisRun,
    OutOfCommandSpells,
    ShuffleUntilReturnFailed,
    ShuffleUntilUnmet {
        reason: ShuffleEndReason,
        presses: i32,
    },
    UnsupportedSetting(UnsupportedSetting),
    TurnLimitRetreatStreak(i32),
    SupportSelectionManual,
    SupportSelectionPreferredNotSet,
    APRanOut,
    WithdrawDisabled,
    LimitCEs(i32),
    QuestItemSettingFailed,
    QuestItemStateUnknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedSetting {
    CardCountStart,
    TurnLimitRetreat,
    SupportAppendSkills,
    SupportScore62,
    SupportGrandScore16,
    SupportNpLevel,
    SupportNoblePhantasms,
    RefillResources,
    RefillSelectedApple,
    ScreenshotDrops,
    ScreenshotBond,
    BoostItem,
    BondTracking,
    Materials,
    LimitMaterials,
    QuestItemUse,
}

impl UnsupportedSetting {
    pub fn key(self) -> &'static str {
        match self {
            UnsupportedSetting::CardCountStart => "command_start_mode",
            UnsupportedSetting::TurnLimitRetreat => "turn_limit_retreat_turns",
            UnsupportedSetting::SupportAppendSkills => "support_append_skill_check",
            UnsupportedSetting::SupportScore62 => "support_score_62_check",
            UnsupportedSetting::SupportGrandScore16 => "support_grand_score_16_check",
            UnsupportedSetting::SupportNpLevel => "support_np_level_check",
            UnsupportedSetting::SupportNoblePhantasms => "support_pref_np_list",
            UnsupportedSetting::RefillResources => "refill_resource_x",
            UnsupportedSetting::RefillSelectedApple => "selected_apple",
            UnsupportedSetting::ScreenshotDrops => "screenshot_drops",
            UnsupportedSetting::ScreenshotBond => "screenshot_bond",
            UnsupportedSetting::BoostItem => "selected_boost_item",
            UnsupportedSetting::BondTracking => "bond_tracking_feature_enabled",
            UnsupportedSetting::Materials => "battle_config_mat",
            UnsupportedSetting::LimitMaterials => "should_limit_mats",
            UnsupportedSetting::QuestItemUse => "quest_use_teapot",
        }
    }
}

impl fmt::Display for UnsupportedSetting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnsupportedSetting::CardCountStart => write!(
                f,
                "the card-count start ({} = CardCount) is not supported; set it to Basic",
                self.key()
            ),
            UnsupportedSetting::TurnLimitRetreat => write!(
                f,
                "the turn-limit retreat (turn_limit_retreat_enabled with {} above 0 on Kr or Jp) is not supported; set the turns to 0 to keep withdrawing on a party wipe",
                self.key()
            ),
            UnsupportedSetting::SupportAppendSkills => write!(
                f,
                "the append skill condition ({} with a preferred servant and support_append_skill_max_1..5) is not supported; turn it off",
                self.key()
            ),
            UnsupportedSetting::SupportScore62 => write!(
                f,
                "the support score +62 condition ({}) is not supported; turn it off",
                self.key()
            ),
            UnsupportedSetting::SupportGrandScore16 => write!(
                f,
                "the Grand score +16 condition ({}) is not supported on Jp servers, where it is read; turn it off",
                self.key()
            ),
            UnsupportedSetting::SupportNpLevel => write!(
                f,
                "the support NP level condition ({} with support_np_min_level above 1) is not supported; turn it off",
                self.key()
            ),
            UnsupportedSetting::SupportNoblePhantasms => write!(
                f,
                "the support Noble Phantasm image condition ({}) is not supported; clear the list",
                self.key()
            ),
            UnsupportedSetting::RefillResources => write!(
                f,
                "AP refill resources ({}) other than copper apples alone are not supported; select only copper apples or none",
                self.key()
            ),
            UnsupportedSetting::RefillSelectedApple => write!(
                f,
                "the selected apple ({}) must be copper while copper apples are used for AP refills",
                self.key()
            ),
            UnsupportedSetting::ScreenshotDrops => write!(
                f,
                "screenshots of the drops ({}) are not supported; turn it off",
                self.key()
            ),
            UnsupportedSetting::ScreenshotBond => write!(
                f,
                "screenshots of the bond screen ({}) are not supported; turn it off",
                self.key()
            ),
            UnsupportedSetting::BoostItem => write!(
                f,
                "boost items ({}) are not supported; set it to disabled",
                self.key()
            ),
            UnsupportedSetting::BondTracking => write!(
                f,
                "bond tracking ({} with bond_result_track or bond_result_stop_on_max on Kr or Jp) is not supported; turn bond_result_track and bond_result_stop_on_max off",
                self.key()
            ),
            UnsupportedSetting::Materials => write!(
                f,
                "material tracking ({}) is not supported; clear the material list",
                self.key()
            ),
            UnsupportedSetting::LimitMaterials => write!(
                f,
                "the material limit ({}) is not supported; turn it off",
                self.key()
            ),
            UnsupportedSetting::QuestItemUse => write!(
                f,
                "using teapots or storm pods ({} or quest_use_storm_pod on Kr or Jp without ignore_teapot_storm_pod_usage) is not supported; turn both off",
                self.key()
            ),
        }
    }
}

impl fmt::Display for ExitReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExitReason::LimitRuns(count) => write!(f, "run limit reached after {count} runs"),
            ExitReason::DirectCardsUnavailable(sequence) => {
                write!(f, "direct cards unavailable: {sequence}")
            }
            ExitReason::SkillCommandParseError(message) => {
                write!(f, "skill command parse error: {message}")
            }
            ExitReason::CardPriorityParseError(message) => f.write_str(message),
            ExitReason::StopAfterThisRun => f.write_str("stopped after this run"),
            ExitReason::OutOfCommandSpells => f.write_str("out of command spells"),
            ExitReason::ShuffleUntilReturnFailed => {
                f.write_str("shuffle did not return to the battle screen")
            }
            ExitReason::ShuffleUntilUnmet { reason, presses } => {
                write!(f, "shuffle ended unmet: {reason} after {presses} presses")
            }
            ExitReason::UnsupportedSetting(setting) => setting.fmt(f),
            ExitReason::TurnLimitRetreatStreak(count) => {
                write!(f, "stopped after {count} retreats in a row")
            }
            ExitReason::SupportSelectionManual => {
                f.write_str("support selection set to manual: pick the support yourself")
            }
            ExitReason::SupportSelectionPreferredNotSet => {
                f.write_str("preferred support selection has no servant or craft essence set")
            }
            ExitReason::APRanOut => f.write_str("AP ran out"),
            ExitReason::WithdrawDisabled => {
                f.write_str("the party was wiped out and withdrawing is turned off")
            }
            ExitReason::LimitCEs(count) => write!(f, "CE drop limit reached after {count} drops"),
            ExitReason::QuestItemSettingFailed => {
                f.write_str("the teapot or storm pod setting could not be confirmed")
            }
            ExitReason::QuestItemStateUnknown => f.write_str(
                "the teapot or storm pod control could not be read, so it may still be on; stopped before the quest starts",
            ),
        }
    }
}
