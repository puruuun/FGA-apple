use std::fmt;
use std::time::Duration;

use automata::{AutomataApi, Pattern};

use super::card::Card;
use super::caster::{CasterOps, DEFAULT_ANIMATION_TIMEOUT};
use super::command_hand::CommandHand;
use super::servant_tracker::{LinkedMap, ServantTracker};
use crate::entrypoints::auto_battle::ExitReason;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::ScriptLog;
use crate::images::Images;
use crate::models::auto_skill_action::{ShuffleCondition, ShuffleUntil as ShuffleUntilAction};
use crate::models::battle::battle_state::BattleState;
use crate::models::field_slot::FieldSlot;
use crate::models::parsed_card::ParsedCard;
use crate::models::team_slot::TeamSlot;
use crate::prefs::battle_config::BattleConfig;
use crate::script_error::ScriptResult;

const SETTLE_WAIT: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShuffleEndReason {
    Met,
    NPShortage,
    MaxReached,
    ReadFailed,
}

impl fmt::Display for ShuffleEndReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ShuffleEndReason::Met => "Met",
            ShuffleEndReason::NPShortage => "NPShortage",
            ShuffleEndReason::MaxReached => "MaxReached",
            ShuffleEndReason::ReadFailed => "ReadFailed",
        })
    }
}

pub trait ShuffleHand<A: AutomataApi> {
    fn open(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<Vec<ParsedCard>>;

    fn read_command_cards(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<Vec<ParsedCard>>;

    fn back(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<bool>;

    fn battle_visible(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<bool>;

    fn wait_for_animation_to_finish(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<()>;

    fn deployed(&self) -> LinkedMap<FieldSlot, TeamSlot>;
}

pub struct BattleHand<'r, A: AutomataApi, C> {
    pub hand: &'r CommandHand,
    pub card: &'r Card,
    pub caster: &'r C,
    pub tracker: &'r mut ServantTracker<A::Pattern>,
    pub config: &'r BattleConfig,
}

impl<A: AutomataApi, C: CasterOps<A>> ShuffleHand<A> for BattleHand<'_, A, C>
where
    A::Pattern: Pattern,
{
    fn open(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<Vec<ParsedCard>> {
        self.hand.open(fgo, self.tracker, self.config)
    }

    fn read_command_cards(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<Vec<ParsedCard>> {
        self.card.read_command_cards(fgo, self.tracker, self.config)
    }

    fn back(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<bool> {
        self.hand.back(fgo)
    }

    fn battle_visible(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<bool> {
        self.hand.battle_visible(fgo)
    }

    fn wait_for_animation_to_finish(&mut self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<()> {
        self.caster
            .wait_for_animation_to_finish(fgo, DEFAULT_ANIMATION_TIMEOUT)
    }

    fn deployed(&self) -> LinkedMap<FieldSlot, TeamSlot> {
        let mut copy = LinkedMap::new();
        for (field, team) in self.tracker.deployed().iter() {
            copy.put(field, *team);
        }
        copy
    }
}

pub fn counts(
    cards: &[ParsedCard],
    deployed: &LinkedMap<FieldSlot, TeamSlot>,
    conditions: &[ShuffleCondition],
) -> Vec<i32> {
    conditions
        .iter()
        .map(|condition| match deployed.get(condition.slot) {
            None | Some(TeamSlot::Unknown) => 0,
            Some(servant) => {
                let count = cards
                    .iter()
                    .filter(|it| {
                        !it.is_stunned
                            && it.servant == *servant
                            && condition.r#type.is_none_or(|t| it.r#type == t)
                    })
                    .count();
                i32::try_from(count).unwrap_or(i32::MAX)
            }
        })
        .collect()
}

pub fn default_conditions() -> Vec<ShuffleCondition> {
    FieldSlot::LIST
        .iter()
        .map(|slot| ShuffleCondition {
            slot: *slot,
            count: 1,
            r#type: None,
        })
        .collect()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShuffleUntil;

impl ShuffleUntil {
    pub fn new() -> Self {
        Self
    }

    fn finish<A: AutomataApi>(
        fgo: &FgoAutomataApi<'_, A>,
        action: &ShuffleUntilAction,
        presses: i32,
        final_counts: &[i32],
        reason: ShuffleEndReason,
    ) -> ScriptResult<()> {
        let mut parts = Vec::new();
        for (condition, count) in action.conditions.iter().zip(final_counts) {
            parts.push(format!("{}:{count}", condition.key()?));
        }
        fgo.messages.log(ScriptLog::ShuffleUntil(format!(
            "presses={presses} reason={reason} counts={}",
            parts.join(",")
        )));
        if reason != ShuffleEndReason::Met && action.stop_if_unmet {
            return Err(ExitReason::ShuffleUntilUnmet { reason, presses }.into());
        }
        Ok(())
    }

    fn require_battle(returned: bool) -> ScriptResult<()> {
        if returned {
            Ok(())
        } else {
            Err(ExitReason::ShuffleUntilReturnFailed.into())
        }
    }

    pub fn execute<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        hand: &mut impl ShuffleHand<A>,
        state: &mut BattleState<A::Pattern>,
        action: &ShuffleUntilAction,
    ) -> ScriptResult<()> {
        state.hakuno_shuffled_this_turn = true;
        let mut presses = 0;
        let mut final_counts = vec![0; action.conditions.len()];
        loop {
            if presses >= action.min {
                let mut cards = hand.open(fgo)?;
                for _ in 0..2 {
                    if !CommandHand::valid(&cards) {
                        fgo.api.wait(fgo.prefs.wait_before_cards(), true)?;
                        cards = hand.read_command_cards(fgo)?;
                    }
                }
                let valid = CommandHand::valid(&cards);
                final_counts = counts(&cards, &hand.deployed(), &action.conditions);
                let met = valid
                    && action
                        .conditions
                        .iter()
                        .zip(&final_counts)
                        .any(|(condition, count)| *count >= condition.count);
                Self::require_battle(hand.back(fgo)?)?;
                fgo.api.wait(SETTLE_WAIT, true)?;
                if !valid || met {
                    let reason = if met {
                        ShuffleEndReason::Met
                    } else {
                        ShuffleEndReason::ReadFailed
                    };
                    return Self::finish(fgo, action, presses, &final_counts, reason);
                }
            }
            if presses == action.max {
                return Self::finish(
                    fgo,
                    action,
                    presses,
                    &final_counts,
                    ShuffleEndReason::MaxReached,
                );
            }
            fgo.api
                .click(fgo.locations.battle.locate_skill(action.skill), 1)?;
            let region = fgo.locations.battle.shuffle_np_shortage_region;
            let close_image = fgo.images.get(Images::Close, None)?;
            if fgo
                .api
                .exists(region, &close_image, Duration::from_secs(1), None)?
            {
                let Some(close) = fgo.api.find(region, &close_image, None)? else {
                    return Err(ExitReason::ShuffleUntilReturnFailed.into());
                };
                fgo.api.wait(SETTLE_WAIT, true)?;
                fgo.api.click_region(close.region, 1)?;
                Self::require_battle(hand.battle_visible(fgo)?)?;
                fgo.api.wait(SETTLE_WAIT, true)?;
                return Self::finish(
                    fgo,
                    action,
                    presses,
                    &final_counts,
                    ShuffleEndReason::NPShortage,
                );
            }
            fgo.api
                .click(fgo.locations.battle.extra_info_window_close_click, 1)?;
            hand.wait_for_animation_to_finish(fgo)?;
            presses += 1;
        }
    }
}
