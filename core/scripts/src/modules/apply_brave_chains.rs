use crate::enums::brave_chain_enum::BraveChainEnum;
use crate::models::model_error::ModelError;
use crate::models::np_usage::NPUsage;
use crate::models::parsed_card::ParsedCard;
use crate::models::team_slot::TeamSlot;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ApplyBraveChains;

fn minus(cards: &[ParsedCard], removed: &[ParsedCard]) -> Vec<ParsedCard> {
    cards
        .iter()
        .copied()
        .filter(|card| !removed.contains(card))
        .collect()
}

fn group_by_servant(cards: &[ParsedCard]) -> Vec<Vec<ParsedCard>> {
    let mut groups: Vec<(TeamSlot, Vec<ParsedCard>)> = Vec::new();
    for card in cards {
        match groups
            .iter_mut()
            .find(|(servant, _)| *servant == card.servant)
        {
            Some((_, group)) => group.push(*card),
            None => groups.push((card.servant, vec![*card])),
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

fn take(cards: &[ParsedCard], count: usize) -> Vec<ParsedCard> {
    cards.iter().take(count).copied().collect()
}

fn out_of_bounds(index: usize, size: usize) -> ModelError {
    ModelError::IndexOutOfBounds(format!("Index {index} out of bounds for length {size}"))
}

impl ApplyBraveChains {
    pub fn new() -> Self {
        Self
    }

    fn rearrange(
        &self,
        cards: Vec<ParsedCard>,
        rearrange: bool,
        np_usage: &NPUsage,
    ) -> Vec<ParsedCard> {
        if rearrange && np_usage.cards_before_np == 0 && np_usage.nps.len() <= 1 {
            let keep = 3usize.saturating_sub(np_usage.nps.len());
            let cards_to_rearrange: Vec<usize> = (0..cards.len()).take(keep).rev().collect();

            if (2..=3).contains(&cards_to_rearrange.len()) {
                let mut swapped = cards;
                swapped.swap(cards_to_rearrange[1], cards_to_rearrange[0]);
                return swapped;
            }
        }

        cards
    }

    fn with_np(
        &self,
        cards: &[ParsedCard],
        rearrange: bool,
        np_usage: &NPUsage,
    ) -> Result<Vec<ParsedCard>, ModelError> {
        let Some(first_np) = np_usage.nps.iter().next() else {
            return Ok(self.rearrange(take(cards, 3), rearrange, np_usage));
        };
        let field_slot = first_np.to_field_slot();

        let matching_cards: Vec<ParsedCard> = cards
            .iter()
            .copied()
            .filter(|card| card.field_slot == Some(field_slot))
            .collect();
        let non_matching_cards = minus(cards, &matching_cards);
        let mut combined_cards = matching_cards;
        combined_cards.extend(non_matching_cards);

        if rearrange && np_usage.nps.len() == 1 && np_usage.cards_before_np == 1 {
            if combined_cards.len() < 2 {
                return Err(out_of_bounds(1, combined_cards.len()));
            }
            combined_cards.swap(0, 1);
        }

        Ok(self.rearrange(combined_cards, rearrange, np_usage))
    }

    fn avoid(&self, cards: &[ParsedCard], rearrange: bool) -> Result<Vec<ParsedCard>, ModelError> {
        let cards_grouped_by_servant = group_by_servant(cards);

        if cards_grouped_by_servant.len() > 1 {
            if rearrange {
                let top_grouped = group_by_servant(&take(cards, 3));

                match top_grouped.len() {
                    1 => {
                        let first = top_grouped[0][0];
                        let group = cards_grouped_by_servant
                            .iter()
                            .find(|group| group.contains(&first))
                            .ok_or_else(|| {
                                ModelError::NoSuchElement(
                                    "Collection contains no element matching the predicate."
                                        .to_string(),
                                )
                            })?;

                        let other_card = cards.iter().copied().find(|card| !group.contains(card));

                        if let Some(other_card) = other_card {
                            let second = top_grouped[0]
                                .get(1)
                                .ok_or_else(|| out_of_bounds(1, top_grouped[0].len()))?;
                            return Ok(vec![first, other_card, *second]);
                        }
                    }
                    2 => {
                        let mut top_sorted = top_grouped;
                        top_sorted.sort_by_key(|group| std::cmp::Reverse(group.len()));

                        let third = top_sorted[0]
                            .get(1)
                            .ok_or_else(|| out_of_bounds(1, top_sorted[0].len()))?;
                        return Ok(vec![top_sorted[0][0], top_sorted[1][0], *third]);
                    }
                    3 => {
                        return Ok(vec![
                            top_grouped[0][0],
                            top_grouped[2][0],
                            top_grouped[1][0],
                        ]);
                    }
                    _ => {}
                }
            } else {
                return Ok(self.legacy_avoid_brave_chains(cards, &cards_grouped_by_servant));
            }
        }

        Ok(Vec::new())
    }

    fn legacy_avoid_brave_chains(
        &self,
        cards: &[ParsedCard],
        cards_grouped_by_servant: &[Vec<ParsedCard>],
    ) -> Vec<ParsedCard> {
        let mut picked_cards: Vec<ParsedCard> = Vec::new();
        let mut remaining_cards: Vec<ParsedCard> = cards.to_vec();
        let mut last_group: Vec<ParsedCard> = Vec::new();

        while let Some(other_servant_card) = remaining_cards
            .iter()
            .copied()
            .find(|card| !last_group.contains(card))
        {
            let Some(group) = cards_grouped_by_servant
                .iter()
                .find(|group| group.contains(&other_servant_card))
            else {
                break;
            };
            last_group = group.clone();

            picked_cards.push(other_servant_card);
            if let Some(index) = remaining_cards
                .iter()
                .position(|card| *card == other_servant_card)
            {
                remaining_cards.remove(index);
            }
        }

        picked_cards
    }

    pub fn pick(
        &self,
        cards: &[ParsedCard],
        brave_chains: BraveChainEnum,
        rearrange: bool,
        np_usage: &NPUsage,
    ) -> Result<Vec<ParsedCard>, ModelError> {
        let picked = match brave_chains {
            BraveChainEnum::None => self.rearrange(take(cards, 3), rearrange, np_usage),
            BraveChainEnum::WithNP => self.with_np(cards, rearrange, np_usage)?,
            BraveChainEnum::Avoid => self.avoid(cards, rearrange)?,
        };

        let not_picked = minus(cards, &picked);

        let mut result = picked;
        result.extend(not_picked);
        Ok(result)
    }
}
