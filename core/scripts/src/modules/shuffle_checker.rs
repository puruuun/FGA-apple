use crate::enums::card_affinity_enum::CardAffinityEnum;
use crate::enums::shuffle_cards_enum::ShuffleCardsEnum;
use crate::models::np_usage::NPUsage;
use crate::models::parsed_card::ParsedCard;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShuffleChecker;

impl ShuffleChecker {
    pub fn new() -> Self {
        Self
    }

    pub fn should_shuffle(
        &self,
        mode: ShuffleCardsEnum,
        cards: &[ParsedCard],
        np_usage: &NPUsage,
    ) -> bool {
        match mode {
            ShuffleCardsEnum::None | ShuffleCardsEnum::FirstTurnStartCondition => false,
            ShuffleCardsEnum::NoEffective => {
                let effective_card_count = cards
                    .iter()
                    .filter(|card| card.affinity == CardAffinityEnum::Weak)
                    .count();

                effective_card_count == 0
            }
            ShuffleCardsEnum::NoNPMatching => {
                if np_usage.nps.is_empty() {
                    false
                } else {
                    let matching_count: usize = np_usage
                        .nps
                        .iter()
                        .map(|np| np.to_field_slot())
                        .map(|field_slot| {
                            cards
                                .iter()
                                .filter(|card| card.field_slot == Some(field_slot))
                                .count()
                        })
                        .sum();

                    matching_count == 0
                }
            }
        }
    }
}
