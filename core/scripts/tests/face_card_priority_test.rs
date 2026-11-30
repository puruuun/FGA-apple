#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;

use battle::{faces, lineup1};
use scripts::enums::card_priority_style::CardPriorityStyle;
use scripts::models::card_priority_per_wave::CardPriorityPerWave;
use scripts::models::command_card::Face;
use scripts::models::servant_card_priority_per_wave::ServantCardPriorityPerWave;
use scripts::models::servant_priority_per_wave::ServantPriorityPerWave;
use scripts::modules::face_card_priority::FaceCardPriority;

#[test]
fn default_priority() {
    let priority = FaceCardPriority::single(
        CardPriorityPerWave::default(),
        None,
        CardPriorityStyle::Affinity,
        ServantCardPriorityPerWave::default(),
    );

    let sorted = faces(&priority.sort(&lineup1(), 0).unwrap());

    assert_eq!(sorted, vec![Face::A, Face::E, Face::B, Face::C, Face::D]);
}

#[test]
fn default_servant_priority() {
    let priority = FaceCardPriority::single(
        CardPriorityPerWave::default(),
        Some(ServantPriorityPerWave::default()),
        CardPriorityStyle::Affinity,
        ServantCardPriorityPerWave::default(),
    );

    let sorted = faces(&priority.sort(&lineup1(), 0).unwrap());

    assert_eq!(sorted, vec![Face::B, Face::A, Face::E, Face::C, Face::D]);
}
