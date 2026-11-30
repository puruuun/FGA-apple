use crate::enums::card_priority_style::CardPriorityStyle;
use crate::enums::card_type_enum::CardTypeEnum;
use crate::models::card_priority_per_wave::CardPriorityPerWave;
use crate::models::card_score::CardScore;
use crate::models::model_error::ModelError;
use crate::models::parsed_card::ParsedCard;
use crate::models::per_entry_settings;
use crate::models::servant_card_key::ServantCardKey;
use crate::models::servant_card_priority_per_wave::ServantCardPriorityPerWave;
use crate::models::servant_priority_per_wave::ServantPriorityPerWave;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceCardPriority {
    card_priority: CardPriorityPerWave,
    servant_priority: ServantPriorityPerWave,
    styles: Vec<CardPriorityStyle>,
    use_servant_priorities: Vec<bool>,
    servant_card_priority: ServantCardPriorityPerWave,
}

fn group_by<K: PartialEq>(
    cards: &[ParsedCard],
    key: impl Fn(&ParsedCard) -> K,
) -> Vec<(K, Vec<ParsedCard>)> {
    let mut groups: Vec<(K, Vec<ParsedCard>)> = Vec::new();
    for card in cards {
        let k = key(card);
        match groups.iter_mut().find(|(existing, _)| *existing == k) {
            Some((_, group)) => group.push(*card),
            None => groups.push((k, vec![*card])),
        }
    }
    groups
}

impl FaceCardPriority {
    pub fn new(
        card_priority: CardPriorityPerWave,
        servant_priority: ServantPriorityPerWave,
        styles: Vec<CardPriorityStyle>,
        use_servant_priorities: Vec<bool>,
        servant_card_priority: ServantCardPriorityPerWave,
    ) -> Self {
        Self {
            card_priority,
            servant_priority,
            styles,
            use_servant_priorities,
            servant_card_priority,
        }
    }

    pub fn single(
        card_priority: CardPriorityPerWave,
        servant_priority: Option<ServantPriorityPerWave>,
        style: CardPriorityStyle,
        servant_card_priority: ServantCardPriorityPerWave,
    ) -> Self {
        let use_servant_priority = servant_priority.is_some();
        Self::new(
            card_priority,
            servant_priority.unwrap_or_default(),
            vec![style],
            vec![use_servant_priority],
            servant_card_priority,
        )
    }

    pub fn style_at(&self, entry: i32) -> CardPriorityStyle {
        per_entry_settings::at(&self.styles, entry, CardPriorityStyle::Affinity)
    }

    pub fn use_servant_priority_at(&self, entry: i32) -> bool {
        self.style_at(entry) != CardPriorityStyle::Servant
            && per_entry_settings::at(&self.use_servant_priorities, entry, false)
    }

    fn apply_card_priority(
        &self,
        cards: &[ParsedCard],
        stage: i32,
    ) -> Result<Vec<ParsedCard>, ModelError> {
        let grouped_by_score = group_by(cards, |card| CardScore::new(card.r#type, card.affinity));

        Ok(self
            .card_priority
            .at_wave(stage)?
            .iter()
            .filter_map(|score| {
                grouped_by_score
                    .iter()
                    .find(|(key, _)| key == score)
                    .map(|(_, group)| group.clone())
            })
            .flatten()
            .collect())
    }

    fn apply_servant_priority(
        &self,
        cards: &[ParsedCard],
        priority: &ServantPriorityPerWave,
        stage: i32,
    ) -> Result<Vec<ParsedCard>, ModelError> {
        let grouped_by_servant = group_by(cards, |card| card.servant);

        let mut picked: Vec<ParsedCard> = Vec::new();
        for servant in priority.at_wave(stage)? {
            if let Some((_, servant_cards)) =
                grouped_by_servant.iter().find(|(key, _)| key == servant)
            {
                let known: Vec<ParsedCard> = servant_cards
                    .iter()
                    .copied()
                    .filter(|card| card.r#type != CardTypeEnum::Unknown)
                    .collect();
                picked.extend(self.apply_card_priority(&known, stage)?);
            }
        }

        let not_picked: Vec<ParsedCard> = cards
            .iter()
            .copied()
            .filter(|card| !picked.contains(card))
            .collect();

        picked.extend(not_picked);
        Ok(picked)
    }

    fn apply_servant_card_priority(&self, cards: &[ParsedCard], stage: i32) -> Vec<ParsedCard> {
        let order = self.servant_card_priority.at_wave(stage);

        let rank = |card: &ParsedCard| -> Option<usize> {
            if card.is_stunned || card.r#type == CardTypeEnum::Unknown {
                return None;
            }
            let position = card.field_slot?.position();
            let key = ServantCardKey {
                field_position: position,
                r#type: card.r#type,
            };
            order.iter().position(|it| *it == key)
        };

        let (mut ranked, unranked): (Vec<ParsedCard>, Vec<ParsedCard>) =
            cards.iter().copied().partition(|card| rank(card).is_some());
        ranked.sort_by_key(|card| rank(card));
        ranked.extend(unranked);
        ranked
    }

    pub fn sort(&self, cards: &[ParsedCard], stage: i32) -> Result<Vec<ParsedCard>, ModelError> {
        if self.style_at(stage) == CardPriorityStyle::Servant {
            Ok(self.apply_servant_card_priority(cards, stage))
        } else if self.use_servant_priority_at(stage) {
            self.apply_servant_priority(cards, &self.servant_priority, stage)
        } else {
            self.apply_card_priority(cards, stage)
        }
    }
}
