use automata::{AutomataApi, Region};

use super::ce_selection::CESelection;
use super::friend_selection::FriendSelection;
use super::servant_selection::ServantSelection;
use super::support_bounds_finder::{SupportBounds, SupportBoundsFinder};
use super::support_friend_checker::SupportFriendChecker;
use super::support_score_selection::SupportScoreSelection;
use super::support_selection_provider::SupportSelectionProvider;
use super::support_selection_result::SupportSelectionResult;
use crate::entrypoints::auto_battle::ExitReason;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::modules::unsupported_settings::{SupportedConfig, refuse_preferred_features};
use crate::prefs::support_preferences::SupportPreferences;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ScrollBarState {
    top_scrollbar: bool,
    moved_scrollbar: bool,
    bottom_scrollbar: bool,
}

impl ScrollBarState {
    fn result_when_no_match(self) -> SupportSelectionResult {
        if self.top_scrollbar || (self.moved_scrollbar && !self.bottom_scrollbar) {
            SupportSelectionResult::ScrollDown
        } else {
            SupportSelectionResult::EarlyRefresh
        }
    }
}

pub struct PreferredSupportSelection<'a, A: AutomataApi> {
    fgo: &'a FgoAutomataApi<'a, A>,
    support_prefs: &'a SupportPreferences,
    bounds_finder: SupportBoundsFinder,
    friend_checker: SupportFriendChecker,
    servant_selection: ServantSelection,
    score_selection: SupportScoreSelection,
    ce_selection: CESelection,
    friend_selection: FriendSelection,
}

impl<'a, A: AutomataApi> PreferredSupportSelection<'a, A> {
    pub fn new(fgo: &'a FgoAutomataApi<'a, A>, supported: SupportedConfig<'a>) -> Self {
        Self {
            fgo,
            support_prefs: &supported.config().support,
            bounds_finder: SupportBoundsFinder::new(),
            friend_checker: SupportFriendChecker::new(),
            servant_selection: ServantSelection::new(),
            score_selection: SupportScoreSelection::new(),
            ce_selection: CESelection::new(),
            friend_selection: FriendSelection::new(),
        }
    }

    fn read_scroll_bar_state(&self) -> ScriptResult<ScrollBarState> {
        let fgo = self.fgo;
        let support = &fgo.locations.support;
        let top = fgo.images.get(Images::SupportScrollBarTop, None)?;
        let top_scrollbar = fgo.api.contains(support.top_scrollbar_region, &top)?;

        if top_scrollbar {
            return Ok(ScrollBarState {
                top_scrollbar: true,
                ..ScrollBarState::default()
            });
        }

        let moved = fgo.images.get(Images::SupportScrollBarMoved, None)?;
        let moved_scrollbar = fgo.api.contains(support.top_scrollbar_region, &moved)?;
        let bottom = fgo.images.get(Images::SupportScrollBarBottom, None)?;
        let bottom_scrollbar = fgo.api.contains(support.bottom_scrollbar_region, &bottom)?;
        Ok(ScrollBarState {
            top_scrollbar: false,
            moved_scrollbar,
            bottom_scrollbar,
        })
    }

    fn is_match(&self, bounds: SupportBounds) -> ScriptResult<Option<Region>> {
        let fgo = self.fgo;
        let prefs = self.support_prefs;
        if prefs.friends_only && !self.friend_checker.is_friend(fgo, Some(bounds))? {
            return Ok(None);
        }

        let matched =
            self.servant_selection
                .check(fgo, prefs, &prefs.preferred_servants, bounds)?
                && self.score_selection.check(fgo, prefs)?
                && self
                    .ce_selection
                    .check(fgo, prefs, &prefs.preferred_ces, bounds)?
                && (!prefs.friends_only
                    || self
                        .friend_selection
                        .check(fgo, &prefs.friend_names, bounds)?);
        Ok(matched.then_some(bounds.region))
    }

    fn select_in_snapshot(&self) -> ScriptResult<SupportSelectionResult> {
        let fgo = self.fgo;
        if self.support_prefs.friends_only && !self.friend_checker.is_friend(fgo, None)? {
            return Ok(SupportSelectionResult::Refresh);
        }

        let mut matched = None;
        for bounds in self.bounds_finder.all(fgo)? {
            if let Some(region) = self.is_match(bounds)? {
                matched = Some(region);
                break;
            }
        }

        match matched {
            Some(region) => {
                fgo.api.click_region(region, 1)?;
                Ok(SupportSelectionResult::Done)
            }
            None => Ok(self.read_scroll_bar_state()?.result_when_no_match()),
        }
    }
}

impl<A: AutomataApi> SupportSelectionProvider for PreferredSupportSelection<'_, A> {
    fn select(&mut self) -> ScriptResult<SupportSelectionResult> {
        let prefs = self.support_prefs;
        if prefs.preferred_servants.is_empty()
            && prefs.preferred_ces.is_empty()
            && prefs.preferred_noble_phantasms.is_empty()
            && !prefs.score62_check
            && !prefs.grand_score16_check
            && !prefs.np_level_check
        {
            return Err(ExitReason::SupportSelectionPreferredNotSet.into());
        }

        refuse_preferred_features(prefs, self.fgo.prefs.game_server())?;

        self.fgo.api.use_same_snap_in(|| self.select_in_snapshot())
    }
}
