#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/fakes.rs"]
mod fakes;

use fakes::FakeApi;
use scripts::enums::spam_enum::SpamEnum;
use scripts::models::enemy_target::EnemyTarget;
use scripts::modules::caster::{Caster, CasterOps};

#[test]
fn spam_is_allowed_for_spam_and_for_danger_only_while_a_target_is_chosen() {
    let caster = Caster::new();
    let mut state = fakes::state();
    let can = |spam, state: &_| CasterOps::<FakeApi>::can_spam(&caster, spam, state);

    assert!(can(SpamEnum::Spam, &state));
    assert!(!can(SpamEnum::Danger, &state));
    assert!(!can(SpamEnum::None, &state));

    state.set_chosen_target(Some(EnemyTarget::B));
    assert!(can(SpamEnum::Spam, &state));
    assert!(can(SpamEnum::Danger, &state));
    assert!(!can(SpamEnum::None, &state));
}
