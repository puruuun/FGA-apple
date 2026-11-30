#![allow(dead_code)]

use scripts::enums::card_affinity_enum::CardAffinityEnum;
use scripts::enums::card_type_enum::CardTypeEnum;
use scripts::models::command_card::Face;
use scripts::models::field_slot::FieldSlot;
use scripts::models::parsed_card::ParsedCard;
use scripts::models::team_slot::TeamSlot;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::execution_profile::ExecutionProfile;
use scripts::prefs::pref_maker::{PrefMaker, PrefStore};

pub fn card(
    face: Face,
    servant: TeamSlot,
    field_slot: Option<FieldSlot>,
    r#type: CardTypeEnum,
    affinity: CardAffinityEnum,
) -> ParsedCard {
    ParsedCard {
        affinity,
        ..ParsedCard::new(face, servant, field_slot, r#type)
    }
}

pub fn scathach1_wb() -> ParsedCard {
    card(
        Face::A,
        TeamSlot::B,
        Some(FieldSlot::B),
        CardTypeEnum::Buster,
        CardAffinityEnum::Weak,
    )
}

pub fn kama2_q() -> ParsedCard {
    card(
        Face::B,
        TeamSlot::A,
        Some(FieldSlot::A),
        CardTypeEnum::Quick,
        CardAffinityEnum::Normal,
    )
}

pub fn nero3_ra() -> ParsedCard {
    card(
        Face::C,
        TeamSlot::C,
        Some(FieldSlot::C),
        CardTypeEnum::Arts,
        CardAffinityEnum::Resist,
    )
}

pub fn nero4_ra() -> ParsedCard {
    card(
        Face::D,
        TeamSlot::C,
        Some(FieldSlot::C),
        CardTypeEnum::Arts,
        CardAffinityEnum::Resist,
    )
}

pub fn scathach5_wq() -> ParsedCard {
    card(
        Face::E,
        TeamSlot::B,
        Some(FieldSlot::B),
        CardTypeEnum::Quick,
        CardAffinityEnum::Weak,
    )
}

pub fn lineup1() -> Vec<ParsedCard> {
    vec![
        scathach1_wb(),
        kama2_q(),
        nero3_ra(),
        nero4_ra(),
        scathach5_wq(),
    ]
}

pub fn lineup2() -> Vec<ParsedCard> {
    vec![
        scathach1_wb(),
        scathach5_wq(),
        kama2_q(),
        nero3_ra(),
        nero4_ra(),
    ]
}

pub fn faces(cards: &[ParsedCard]) -> Vec<Face> {
    cards.iter().map(|card| card.card).collect()
}

pub fn test_execution_profile() -> ExecutionProfile {
    let store = PrefStore::new();
    ExecutionProfile::read(&mut PrefMaker::new(&store), "")
}

pub fn battle_config(primary: ExecutionProfile) -> BattleConfig {
    let mut config = BattleConfig::from_store("", &PrefStore::new());
    config.execution = primary;
    config
}
