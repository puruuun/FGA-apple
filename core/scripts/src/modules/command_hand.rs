use std::collections::HashSet;
use std::time::Duration;

use automata::{AutomataApi, Pattern};

use super::card::Card;
use super::servant_tracker::ServantTracker;
use crate::enums::card_type_enum::CardTypeEnum;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::models::command_card::Face;
use crate::models::parsed_card::ParsedCard;
use crate::models::team_slot::TeamSlot;
use crate::prefs::battle_config::BattleConfig;
use crate::script_error::ScriptResult;

const SCREEN_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CommandHand {
    card: Card,
}

impl CommandHand {
    pub fn new(card: Card) -> Self {
        Self { card }
    }

    pub fn open<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &ServantTracker<A::Pattern>,
        config: &BattleConfig,
    ) -> ScriptResult<Vec<ParsedCard>>
    where
        A::Pattern: Pattern,
    {
        fgo.api.click(fgo.locations.battle.attack_click, 1)?;
        fgo.api.wait_vanish(
            fgo.locations.battle.screen_check_region,
            &*fgo.images.get(Images::BattleScreen, None)?,
            SCREEN_TIMEOUT,
            None,
        )?;
        fgo.api.wait(fgo.prefs.wait_before_cards(), true)?;
        self.card.read_command_cards(fgo, tracker, config)
    }

    pub fn back<A: AutomataApi>(&self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<bool> {
        fgo.api.click(fgo.locations.attack.back_click, 1)?;
        self.battle_visible(fgo)
    }

    pub fn battle_visible<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<bool> {
        Ok(fgo.api.exists(
            fgo.locations.battle.screen_check_region,
            &*fgo.images.get(Images::BattleScreen, None)?,
            SCREEN_TIMEOUT,
            None,
        )?)
    }

    pub fn valid(cards: &[ParsedCard]) -> bool {
        let faces: HashSet<Face> = cards.iter().map(|card| card.card).collect();
        let all: HashSet<Face> = Face::LIST.iter().copied().collect();
        cards.len() == Face::LIST.len()
            && faces == all
            && !cards.iter().any(|card| {
                !card.is_stunned
                    && (card.r#type == CardTypeEnum::Unknown || card.servant == TeamSlot::Unknown)
            })
    }
}
