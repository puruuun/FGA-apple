#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;

use battle::lineup1;
use scripts::enums::shuffle_cards_enum::ShuffleCardsEnum;
use scripts::models::np_usage::NPUsage;
use scripts::modules::shuffle_checker::ShuffleChecker;

#[test]
fn no_shuffle() {
    let checker = ShuffleChecker::new();

    let should = checker.should_shuffle(ShuffleCardsEnum::None, &lineup1(), &NPUsage::none());
    assert!(!should);
}

#[test]
fn first_turn_start_condition_mode_cannot_shuffle_after_commands_start() {
    let checker = ShuffleChecker::new();
    assert!(!checker.should_shuffle(
        ShuffleCardsEnum::FirstTurnStartCondition,
        &lineup1(),
        &NPUsage::none()
    ));
}
