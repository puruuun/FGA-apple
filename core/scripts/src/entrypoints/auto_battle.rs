use std::convert::Infallible;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use automata::{AutomataApi, AutomataResult, Clock, Match, Pattern, Region};

use crate::enums::game_server_enum::{GameServer, GameServers};
use crate::enums::support_selection_mode_enum::SupportSelectionModeEnum;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::{ScriptLog, ScriptNotify};
use crate::images::Images;
use crate::locations::script_area_transforms::IScriptAreaTransforms;
use crate::models::boost_item::BoostItem;
use crate::models::field_slot::FieldSlot;
use crate::modules::battle::Battle;
use crate::modules::capture_battle_tracker::CaptureBattleTracker;
use crate::modules::ce_drops_tracker::{CEDropsTracker, CeLimitAfter};
use crate::modules::connection_retry::ConnectionRetry;
use crate::modules::mission_popup_clear::MissionPopupClear;
use crate::modules::quest_launch::QuestLaunch;
use crate::modules::refill::Refill;
use crate::modules::shuffle_until::ShuffleEndReason;
use crate::modules::support::Support;
use crate::modules::support_screen::SupportScreen;
use crate::modules::support_screen_refresher::SupportScreenRefresher;
use crate::modules::unsupported_settings::{SupportedConfig, SupportedRun, bond_tracking_enabled};
use crate::modules::withdraw::Withdraw;
use crate::script_error::{ScriptError, ScriptResult};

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
    Abort,
    Unexpected(String),
    CEGet,
    FirstClearRewards,
    InventoryFull,
    PodUseConfirmation,
    SupportNotFromRun,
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
    RefillCopperCount,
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
            UnsupportedSetting::RefillCopperCount => "copperApple",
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
            UnsupportedSetting::RefillCopperCount => write!(
                f,
                "the copper apple count ({}) is negative; set it to the number of copper apples you have",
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
            ExitReason::Abort => f.write_str("stopped"),
            ExitReason::Unexpected(message) => write!(f, "unexpected error: {message}"),
            ExitReason::CEGet => f.write_str("a craft essence was obtained"),
            ExitReason::FirstClearRewards => f.write_str("first clear rewards were shown"),
            ExitReason::InventoryFull => f.write_str("the inventory is full"),
            ExitReason::PodUseConfirmation => f.write_str(
                "the game asks to confirm using Ordeal Call pods; stopped before confirming",
            ),
            ExitReason::SupportNotFromRun => f.write_str(
                "the support screen refresher was not built from this run's checked configuration",
            ),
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
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunLimitAfter {
    pub should_limit_runs: bool,
    pub limit_runs: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitState {
    pub times_ran: i32,
    pub run_limit: Option<i32>,
    pub times_refilled: i32,
    pub refill_limit: Option<i32>,
    pub ce_drop_count: i32,
    pub wipe_withdraw_count: i32,
    pub turn_limit_retreat_count: i32,
    pub run_limit_after: RunLimitAfter,
    pub copper_apples_after: Option<i32>,
    pub ce_limit_after: CeLimitAfter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoBattleExit {
    pub reason: ExitReason,
    pub state: ExitState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Retry,
    Battle,
    Menu,
    StartingNp,
    BondLevel,
    Result,
    Drops,
    QuestReward,
    Support,
    Repeat,
    OrdealCallOutOfPods,
    InterludeEnd,
    Withdraw,
    StorySkip,
    FriendRequest,
    Bond10CEReward,
    CeRewardDetails,
    DeathAnimation,
    RankUp,
    BetweenWaves,
}

const SCREENS: [Screen; 20] = [
    Screen::Retry,
    Screen::Battle,
    Screen::Menu,
    Screen::StartingNp,
    Screen::BondLevel,
    Screen::Result,
    Screen::Drops,
    Screen::QuestReward,
    Screen::Support,
    Screen::Repeat,
    Screen::OrdealCallOutOfPods,
    Screen::InterludeEnd,
    Screen::Withdraw,
    Screen::StorySkip,
    Screen::FriendRequest,
    Screen::Bond10CEReward,
    Screen::CeRewardDetails,
    Screen::DeathAnimation,
    Screen::RankUp,
    Screen::BetweenWaves,
];

fn refuse(setting: UnsupportedSetting) -> ScriptError {
    ExitReason::UnsupportedSetting(setting).into()
}

pub struct AutoBattle<'a, A: AutomataApi> {
    fgo: &'a FgoAutomataApi<'a, A>,
    supported: SupportedConfig<'a>,
    battle: Battle<'a, A>,
    support: Support<'a, A>,
    refill: Refill,
    quest_launch: QuestLaunch,
    withdraw: Withdraw,
    connection_retry: ConnectionRetry,
    ce_drops: CEDropsTracker,
    capture: CaptureBattleTracker,
    mission_popup_clear: MissionPopupClear,
    clock: Rc<dyn Clock>,
    is_continuing: bool,
    story_skip_possible: bool,
    is_in_battle: bool,
    mission_popup_cleared_for_repeat: bool,
}

impl<'a, A: AutomataApi> AutoBattle<'a, A>
where
    A::Pattern: Pattern,
{
    pub fn new(
        fgo: &'a FgoAutomataApi<'a, A>,
        run: SupportedRun<'a>,
        screen: &'a dyn SupportScreen,
        refresher: &'a SupportScreenRefresher<'a, A>,
        clock: Rc<dyn Clock>,
    ) -> ScriptResult<Self> {
        let parts = run.into_parts();
        let supported = parts.supported;
        if !refresher.is_for(screen, supported) {
            return Err(ExitReason::SupportNotFromRun.into());
        }
        let battle = Battle::new(fgo, supported, Rc::clone(&clock))?;
        let support = Support::new(fgo, supported, screen, refresher);
        let quest_launch = QuestLaunch::new(supported.config().party, fgo.prefs.quest_tuning());
        Ok(Self {
            fgo,
            supported,
            battle,
            support,
            refill: Refill::new(parts.refill),
            quest_launch,
            withdraw: Withdraw::new(),
            connection_retry: ConnectionRetry::new(),
            ce_drops: CEDropsTracker::new(),
            capture: CaptureBattleTracker::new(),
            mission_popup_clear: MissionPopupClear::new(fgo.locations.mission_popup_clear_click),
            clock,
            is_continuing: false,
            story_skip_possible: true,
            is_in_battle: false,
            mission_popup_cleared_for_repeat: false,
        })
    }

    pub fn battle(&self) -> &Battle<'a, A> {
        &self.battle
    }

    pub fn script(&mut self) -> Result<Infallible, AutoBattleExit> {
        let Err(error) = self.run_loop();
        let reason = if error.is_script_abort() {
            ExitReason::Abort
        } else {
            match error {
                ScriptError::BattleExit(reason) => reason,
                other => ExitReason::Unexpected(other.to_string()),
            }
        };
        let state = self.finish_run();
        Err(AutoBattleExit { reason, state })
    }

    fn finish_run(&self) -> ExitState {
        let per_server = self.fgo.prefs.selected_server_config_pref();
        let runs = self.battle.state().runs();
        let mut run_limit_after = RunLimitAfter {
            should_limit_runs: per_server.should_limit_runs,
            limit_runs: per_server.limit_runs,
        };
        if run_limit_after.should_limit_runs {
            run_limit_after.limit_runs -= runs;
            if run_limit_after.limit_runs <= 0 {
                run_limit_after.limit_runs = 1;
                run_limit_after.should_limit_runs = false;
            }
        }
        let retreat = self.battle.turn_limit_retreat();
        ExitState {
            times_ran: runs,
            run_limit: per_server
                .should_limit_runs
                .then_some(per_server.limit_runs),
            times_refilled: self.refill.times_refilled(),
            refill_limit: self.refill.copper_count(),
            ce_drop_count: self.ce_drops.count(),
            wipe_withdraw_count: retreat.wipe_count(),
            turn_limit_retreat_count: retreat.turn_limit_count(),
            run_limit_after,
            copper_apples_after: self.refill.copper_count_after(),
            ce_limit_after: self.ce_drops.limit_after(self.fgo.prefs),
        }
    }

    fn run_loop(&mut self) -> ScriptResult<Infallible> {
        self.capture.start(self.fgo);
        loop {
            if let Some(screen) = self.detect()? {
                self.act(screen)?;
            }
            self.fgo.api.wait(Duration::from_millis(500), true)?;
        }
    }

    fn detect(&self) -> ScriptResult<Option<Screen>> {
        self.fgo.api.use_same_snap_in(|| {
            for screen in SCREENS {
                if self.validate(screen)? {
                    return Ok(Some(screen));
                }
            }
            Ok(None)
        })
    }

    fn contains(&self, region: Region, image: Images) -> ScriptResult<bool> {
        Ok(self
            .fgo
            .api
            .contains(region, &*self.fgo.images.get(image, None)?)?)
    }

    fn exists(&self, region: Region, image: Images, similarity: f64) -> ScriptResult<bool> {
        Ok(self.fgo.api.exists(
            region,
            &*self.fgo.images.get(image, None)?,
            Duration::ZERO,
            Some(similarity),
        )?)
    }

    fn validate(&self, screen: Screen) -> ScriptResult<bool> {
        let fgo = self.fgo;
        let l = fgo.locations;
        match screen {
            Screen::Retry => self.connection_retry.needs_to_retry(fgo),
            Screen::Battle => self.battle.is_idle(),
            Screen::Menu => self.contains(l.menu_screen_region, Images::Menu),
            Screen::StartingNp => Ok(
                fgo.prefs.game_server().better_fgo() && fgo.api.is_white(l.np_started_region)?
            ),
            Screen::BondLevel => {
                if bond_tracking_enabled(self.supported.config(), fgo.prefs) {
                    return Err(refuse(UnsupportedSetting::BondTracking));
                }
                self.contains(l.result_bond_region, Images::Bond)
            }
            Screen::Result => {
                for (image, region) in [
                    (Images::Result, l.result_screen_region),
                    (Images::MasterLevelUp, l.result_master_lvl_up_region),
                    (Images::MasterExp, l.result_master_exp_region),
                ] {
                    if self.contains(region, image)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Screen::Drops => self.contains(l.result_mat_rewards_region, Images::MatRewards),
            Screen::QuestReward => self.contains(l.result_quest_reward_region, Images::QuestReward),
            Screen::Support => Ok(is_in_support(fgo)?),
            Screen::Repeat => Ok(self.find_repeat_button()?.is_some()),
            Screen::OrdealCallOutOfPods => {
                Ok(fgo.find_image(l.ordeal_call_out_of_pods_region, Images::Close)?)
            }
            Screen::InterludeEnd => self.contains(l.interlude_end_screen_close, Images::Close),
            Screen::Withdraw => self.withdraw.needs_to_withdraw(fgo),
            Screen::StorySkip => Ok(fgo.prefs.story_skip()
                && self.story_skip_possible
                && self.exists(l.menu_story_skip_region, Images::StorySkip, 0.7)?),
            Screen::FriendRequest => self.is_friend_request_screen(),
            Screen::Bond10CEReward => {
                self.exists(l.result_ce_reward_region, Images::Bond10Reward, 0.75)
            }
            Screen::CeRewardDetails => {
                self.contains(l.result_ce_reward_details_region, Images::CEDetails)
            }
            Screen::DeathAnimation => {
                if !self.is_in_battle {
                    return Ok(false);
                }
                let mut present = 0;
                for slot in FieldSlot::LIST {
                    if self.exists(
                        l.battle.servant_present_region(slot)?,
                        Images::ServantExist,
                        0.70,
                    )? {
                        present += 1;
                    }
                }
                Ok((1..=2).contains(&present))
            }
            Screen::RankUp => self.contains(l.rank_up_region, Images::RankUp),
            Screen::BetweenWaves => Ok(self.is_in_battle && fgo.api.is_black(l.np_started_region)?),
        }
    }

    fn act(&mut self, screen: Screen) -> ScriptResult<()> {
        let fgo = self.fgo;
        let l = fgo.locations;
        match screen {
            Screen::Retry => self.connection_retry.retry(fgo),
            Screen::Battle => self.battle_turn(),
            Screen::Menu => self.menu(),
            Screen::StartingNp => {
                fgo.api.wait(Duration::from_millis(600), true)?;
                Ok(fgo
                    .api
                    .click(l.battle.battle_safe_middle_of_screen_click, 10)?)
            }
            Screen::BondLevel => {
                if fgo.prefs.screenshot_bond() {
                    return Err(refuse(UnsupportedSetting::ScreenshotBond));
                }
                self.result()
            }
            Screen::Result => self.result(),
            Screen::Drops => self.drop_screen(),
            Screen::QuestReward => self.quest_reward(),
            Screen::Support => self.support(),
            Screen::Repeat => self.repeat_quest(),
            Screen::OrdealCallOutOfPods => Ok(fgo.api.click(l.ordeal_call_out_of_pods_click, 1)?),
            Screen::InterludeEnd => Ok(fgo.api.click(l.interlude_close_click, 1)?),
            Screen::Withdraw => self.wipe_withdraw(),
            Screen::StorySkip => {
                fgo.api.click(l.menu_story_skip_click, 1)?;
                fgo.api.wait(Duration::from_millis(500), true)?;
                Ok(fgo.api.click(l.menu_story_skip_yes_click, 1)?)
            }
            Screen::FriendRequest => self.skip_friend_request_screen(),
            Screen::Bond10CEReward => {
                if fgo.prefs.screenshot_bond() {
                    return Err(refuse(UnsupportedSetting::ScreenshotBond));
                }
                Ok(fgo.api.click(l.script_area().center(), 1)?)
            }
            Screen::CeRewardDetails => self.ce_reward_details(),
            Screen::DeathAnimation | Screen::BetweenWaves => Ok(fgo
                .api
                .click(l.battle.battle_safe_middle_of_screen_click, 1)?),
            Screen::RankUp => Ok(fgo.api.click(l.middle_of_screen_click, 1)?),
        }
    }

    fn battle_turn(&mut self) -> ScriptResult<()> {
        self.story_skip_possible = false;
        self.is_in_battle = true;
        self.mission_popup_cleared_for_repeat = false;
        self.battle.perform_battle()?;
        if self.battle.turn_limit_retreat().pending() {
            return Err(refuse(UnsupportedSetting::TurnLimitRetreat));
        }
        Ok(())
    }

    fn menu(&mut self) -> ScriptResult<()> {
        self.is_continuing = false;
        self.battle.reset_state()?;
        self.show_refills_and_runs_message();
        self.fgo
            .api
            .click(self.fgo.locations.menu_select_quest_click, 1)?;
        self.after_selecting_quest()
    }

    fn refuse_result_features(&self) -> ScriptResult<()> {
        if bond_tracking_enabled(self.supported.config(), self.fgo.prefs) {
            return Err(refuse(UnsupportedSetting::BondTracking));
        }
        if self.fgo.prefs.screenshot_bond() {
            return Err(refuse(UnsupportedSetting::ScreenshotBond));
        }
        Ok(())
    }

    fn result(&mut self) -> ScriptResult<()> {
        self.refuse_result_features()?;
        self.is_in_battle = false;
        self.fgo.api.click(self.fgo.locations.result_click, 15)?;
        self.story_skip_possible = true;
        Ok(())
    }

    fn drop_screen(&mut self) -> ScriptResult<()> {
        let fgo = self.fgo;
        self.ce_drops
            .look_for_ce_drops(fgo, self.battle.state_mut())?;
        if !self.supported.config().materials.is_empty() {
            return Err(refuse(UnsupportedSetting::Materials));
        }
        if fgo.prefs.selected_server_config_pref().should_limit_mats {
            return Err(refuse(UnsupportedSetting::LimitMaterials));
        }
        if fgo.prefs.screenshot_drops() {
            return Err(refuse(UnsupportedSetting::ScreenshotDrops));
        }
        Ok(fgo
            .api
            .click_region(fgo.locations.result_mat_rewards_region, 1)?)
    }

    fn quest_reward(&mut self) -> ScriptResult<()> {
        if self.fgo.prefs.stop_on_first_clear_rewards() {
            self.battle.state_mut().next_run();
            return Err(ExitReason::FirstClearRewards.into());
        }
        Ok(self.fgo.api.click(self.fgo.locations.result_click, 1)?)
    }

    fn ce_reward_details(&mut self) -> ScriptResult<()> {
        if self.fgo.prefs.stop_on_ce_get() {
            self.battle.state_mut().next_run();
            return Err(ExitReason::CEGet.into());
        }
        self.fgo.messages.notify(ScriptNotify::CEGet);
        Ok(self
            .fgo
            .api
            .click(self.fgo.locations.result_ce_reward_close_click, 1)?)
    }

    fn support(&mut self) -> ScriptResult<()> {
        self.support.select_support()?;
        if !self.is_continuing {
            self.fgo.api.wait(Duration::from_secs(4), true)?;
            self.quest_launch.start(self.fgo)?;
            self.use_boost_item()?;
            self.story_skip_possible = true;
            self.fgo.api.wait(Duration::from_secs(5), true)?;
        }
        Ok(())
    }

    fn use_boost_item(&self) -> ScriptResult<()> {
        if BoostItem::of(self.fgo.prefs.boost_item_selection_mode()) != BoostItem::Disabled {
            return Err(refuse(UnsupportedSetting::BoostItem));
        }
        Ok(())
    }

    fn find_repeat_button(&self) -> ScriptResult<Option<Match>> {
        let fgo = self.fgo;
        let region = fgo.locations.continue_region;
        let found = fgo
            .api
            .find(region, &*fgo.images.get(Images::Repeat, None)?, None)?;
        if found.is_none() && matches!(fgo.prefs.game_server(), GameServer::Jp(_)) {
            return Ok(fgo.api.find(
                region,
                &*fgo.images.get(Images::Repeat, Some(GameServers::DEFAULT))?,
                None,
            )?);
        }
        Ok(found)
    }

    fn repeat_quest(&mut self) -> ScriptResult<()> {
        let fgo = self.fgo;
        self.is_continuing = true;
        self.story_skip_possible = false;
        self.battle.reset_state()?;
        if fgo.prefs.mission_popup_clear() && !self.mission_popup_cleared_for_repeat {
            self.mission_popup_cleared_for_repeat = true;
            self.mission_popup_clear.clear(
                fgo.api,
                &*self.clock,
                fgo.prefs.mission_popup_clear_duration(),
            )?;
        }
        let Some(found) = self.find_repeat_button()? else {
            return Ok(());
        };
        if found.region.x() > fgo.locations.script_area().center().x + 350 {
            self.use_boost_item()?;
        }
        fgo.api.click_region(found.region, 1)?;
        self.mission_popup_cleared_for_repeat = false;
        self.show_refills_and_runs_message();
        self.after_selecting_quest()
    }

    fn is_friend_request_screen(&self) -> ScriptResult<bool> {
        self.contains(
            self.fgo.locations.result_friend_request_region,
            Images::SupportExtra,
        )
    }

    fn skip_friend_request_screen(&mut self) -> ScriptResult<()> {
        let fgo = self.fgo;
        let support = &self.supported.config().support;
        let send = support.selection_mode == SupportSelectionModeEnum::Preferred
            && support.auto_friend_request
            && !support.friends_only;
        if !send {
            fgo.api
                .click(fgo.locations.result_friend_request_reject_click, 1)?;
            fgo.messages.log(ScriptLog::FriendRequest {
                sent: false,
                fallback_reject: false,
            });
            return Ok(());
        }
        fgo.api
            .click(fgo.locations.result_friend_request_send_click, 1)?;
        fgo.api.wait(Duration::from_secs(1), true)?;
        let fallback_reject = fgo
            .api
            .use_same_snap_in(|| self.is_friend_request_screen())?;
        if fallback_reject {
            fgo.api
                .click(fgo.locations.result_friend_request_reject_click, 1)?;
        }
        fgo.messages.log(ScriptLog::FriendRequest {
            sent: true,
            fallback_reject,
        });
        Ok(())
    }

    fn wipe_withdraw(&mut self) -> ScriptResult<()> {
        if !self
            .withdraw
            .withdraw(self.fgo, self.battle.turn_limit_retreat_mut())?
        {
            return Ok(());
        }
        self.is_in_battle = false;
        self.story_skip_possible = true;
        self.is_continuing = false;
        self.battle.abandon_run();
        self.battle.turn_limit_retreat().check_streak()?;
        Ok(())
    }

    fn show_refills_and_runs_message(&self) {
        let runs = self.battle.state().runs();
        if runs < 1 {
            return;
        }
        self.fgo.messages.notify(ScriptNotify::BetweenRuns {
            refills: self.refill.times_refilled(),
            runs,
            ce_drops: self.ce_drops.count(),
        });
    }

    fn is_inventory_full(&self) -> ScriptResult<bool> {
        Ok(matches!(
            self.fgo.prefs.game_server(),
            GameServer::En(_) | GameServer::Jp(_) | GameServer::Kr
        ) && self.contains(
            self.fgo.locations.inventory_full_region,
            Images::InventoryFull,
        )?)
    }

    fn after_selecting_quest(&mut self) -> ScriptResult<()> {
        let fgo = self.fgo;
        let l = fgo.locations;
        fgo.api.wait(Duration::from_millis(2500), true)?;
        let (close_screen, inventory_full, confirm_pod_usage) =
            fgo.api.use_same_snap_in(|| -> ScriptResult<_> {
                let close = fgo.find_image(l.ordeal_call_out_of_pods_region, Images::Close)?;
                let full = self.is_inventory_full()?;
                let confirm =
                    fgo.find_image(l.ordeal_call_confirm_pod_use_region, Images::StartQuest)?;
                Ok((close, full, confirm))
            })?;
        if close_screen {
            return Err(ExitReason::LimitRuns(self.battle.state().runs()).into());
        }
        if inventory_full {
            return Err(ExitReason::InventoryFull.into());
        }
        if confirm_pod_usage {
            return Err(ExitReason::PodUseConfirmation.into());
        }
        self.refill.refill(fgo)
    }
}
