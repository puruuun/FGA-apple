use automata::{AutomataApi, Pattern, Region};

use super::card_swap_icon::CardSwapIcon;
use super::servant_tracker::ServantTracker;
use crate::enums::card_affinity_enum::CardAffinityEnum;
use crate::enums::card_type_enum::CardTypeEnum;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::{ScriptLog, ScriptNotify};
use crate::images::Images;
use crate::models::command_card::Face;
use crate::models::parsed_card::ParsedCard;
use crate::models::team_slot::TeamSlot;
use crate::prefs::battle_config::BattleConfig;
use crate::script_error::ScriptResult;

pub fn swap_type<E>(
    r#type: CardTypeEnum,
    stunned: bool,
    enabled: bool,
    is_present: impl FnOnce() -> Result<bool, E>,
) -> Result<CardTypeEnum, E> {
    if enabled
        && !stunned
        && (r#type == CardTypeEnum::Buster || r#type == CardTypeEnum::Quick)
        && is_present()?
    {
        Ok(CardTypeEnum::Arts)
    } else {
        Ok(r#type)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CardParser {
    card_swap_icon: CardSwapIcon,
}

fn contains<A: AutomataApi>(
    fgo: &FgoAutomataApi<'_, A>,
    region: Region,
    image: Images,
) -> ScriptResult<bool> {
    Ok(fgo.api.contains(region, &*fgo.images.get(image, None)?)?)
}

fn label(card: Face) -> &'static str {
    match card {
        Face::A => "A",
        Face::B => "B",
        Face::C => "C",
        Face::D => "D",
        Face::E => "E",
    }
}

fn type_name(r#type: CardTypeEnum) -> &'static str {
    match r#type {
        CardTypeEnum::Buster => "Buster",
        CardTypeEnum::Arts => "Arts",
        CardTypeEnum::Quick => "Quick",
        CardTypeEnum::Unknown => "Unknown",
    }
}

impl CardParser {
    pub fn new(card_swap_icon: CardSwapIcon) -> Self {
        Self { card_swap_icon }
    }

    fn affinity<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        card: Face,
    ) -> ScriptResult<CardAffinityEnum> {
        let region = fgo.locations.attack.affinity_region(card)?;

        if contains(fgo, region, Images::Weak)? {
            return Ok(CardAffinityEnum::Weak);
        }

        if contains(fgo, region, Images::Resist)? {
            return Ok(CardAffinityEnum::Resist);
        }

        Ok(CardAffinityEnum::Normal)
    }

    fn is_stunned<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        card: Face,
    ) -> ScriptResult<bool> {
        let type_region = fgo.locations.attack.type_region(card)?;
        let stun_region = Region::new(type_region.x(), 930, 248, 188)?;

        let images = [
            fgo.images.get(Images::Stun, None)?,
            fgo.images.get(Images::Immobilized, None)?,
            fgo.images.get(Images::StunBuster, None)?,
            fgo.images.get(Images::StunArts, None)?,
            fgo.images.get(Images::StunQuick, None)?,
        ];
        let patterns: Vec<&A::Pattern> = images.iter().map(|image| &**image).collect();
        Ok(fgo.api.contains_collection(stun_region, &patterns)?)
    }

    fn card_type<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        card: Face,
    ) -> ScriptResult<CardTypeEnum> {
        let region = fgo.locations.attack.type_region(card)?;

        if contains(fgo, region, Images::Buster)? {
            return Ok(CardTypeEnum::Buster);
        }

        if contains(fgo, region, Images::Arts)? {
            return Ok(CardTypeEnum::Arts);
        }

        if contains(fgo, region, Images::Quick)? {
            return Ok(CardTypeEnum::Quick);
        }

        Ok(CardTypeEnum::Unknown)
    }

    pub fn parse<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        servant_tracker: &ServantTracker<A::Pattern>,
        battle_config: &BattleConfig,
    ) -> ScriptResult<Vec<ParsedCard>>
    where
        A::Pattern: Pattern,
    {
        let swap_enabled = battle_config.card_swap_detection;
        let cards_grouped_by_servant = servant_tracker.face_cards_grouped_by_servant(fgo)?;

        let mut cards = Vec::new();
        for card in Face::LIST {
            let stunned = self.is_stunned(fgo, card)?;
            let original_type = if stunned {
                CardTypeEnum::Unknown
            } else {
                self.card_type(fgo, card)?
            };
            let r#type = swap_type(original_type, stunned, swap_enabled, || {
                self.card_swap_icon.is_present(fgo, card)
            })?;
            let swapped_from = (r#type != original_type).then_some(original_type);
            if let Some(from) = swapped_from {
                fgo.messages.log(ScriptLog::FaceCardCheck(format!(
                    "{}: {} -> {} (swap icon)",
                    label(card),
                    type_name(from),
                    type_name(r#type)
                )));
            }
            let affinity = if r#type == CardTypeEnum::Unknown {
                CardAffinityEnum::Normal
            } else {
                self.affinity(fgo, card)?
            };

            let servant = cards_grouped_by_servant
                .iter()
                .find(|(_, faces)| faces.contains(&card))
                .map_or(TeamSlot::Unknown, |(servant, _)| *servant);

            let field_slot = servant_tracker
                .deployed()
                .iter()
                .find(|(_, team)| **team == servant)
                .map(|(field, _)| field);

            cards.push(ParsedCard {
                card,
                is_stunned: stunned,
                r#type,
                affinity,
                servant,
                field_slot,
                swapped_from,
            });
        }

        let mut unknown_card_types = false;
        let mut unknown_servants = false;
        let failed_to_determine: Vec<Face> = cards
            .iter()
            .filter(|it| {
                if it.is_stunned {
                    false
                } else if it.r#type == CardTypeEnum::Unknown {
                    unknown_card_types = true;
                    true
                } else if it.servant == TeamSlot::Unknown
                    && servant_tracker.face_card_check_enabled()
                {
                    unknown_servants = true;
                    true
                } else {
                    false
                }
            })
            .map(|it| it.card)
            .collect();

        if !failed_to_determine.is_empty() {
            fgo.messages.notify(ScriptNotify::FailedToDetermineCards {
                cards: failed_to_determine,
                unknown_card_types,
                unknown_servants,
            });
        }

        Ok(cards)
    }
}
