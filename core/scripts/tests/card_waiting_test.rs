#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;
#[path = "common/fakes.rs"]
mod fakes;

use fakes::{Call, FakeCaster, World};
use scripts::enums::brave_chain_enum::BraveChainEnum;
use scripts::enums::card_type_enum::CardTypeEnum;
use scripts::enums::command_start_mode::CommandStartMode;
use scripts::enums::spam_enum::SpamEnum;
use scripts::models::battle::command_position::CommandPosition;
use scripts::models::command_card::{CommandCard, Face, NP};
use scripts::models::field_slot::FieldSlot;
use scripts::models::np_usage::NPUsage;
use scripts::models::parsed_card::ParsedCard;
use scripts::models::spam_config::{NpSpamConfig, ServantSpamConfig};
use scripts::models::team_slot::TeamSlot;
use scripts::modules::battle_execution::BattleExecution;
use scripts::modules::face_card_check_policy::FaceCardReasonKind;
use scripts::modules::servant_tracker::ServantTracker;
use scripts::prefs::battle_config::BattleConfig;

#[test]
fn waiting_cards_suppress_real_np_spam_while_normal_calls_preserve_it() {
    let world = World::basic();
    let deployed = fakes::deployed(&[(FieldSlot::A, TeamSlot::A)]);
    let mut state = fakes::state();
    state.next_stage();
    state.next_stage();
    state.next_stage();
    state.command_position = Some(CommandPosition::at(0, 0));
    let caster = FakeCaster::spamming(SpamEnum::Spam);
    let cards: Vec<ParsedCard> = Face::LIST
        .iter()
        .map(|face| ParsedCard::new(*face, TeamSlot::A, Some(FieldSlot::A), CardTypeEnum::Buster))
        .collect();
    let mut config = battle::battle_config(battle::test_execution_profile());
    config.command_start_mode = CommandStartMode::Basic;
    config.spam = vec![ServantSpamConfig {
        np: NpSpamConfig {
            waves: [1].into_iter().collect(),
            spam: SpamEnum::Spam,
        },
        ..ServantSpamConfig::default()
    }];
    let execution = BattleExecution::new(&config).unwrap();
    let click = |allow| {
        fakes::click_cards(
            &world,
            &execution,
            &deployed,
            &state,
            &caster,
            &cards,
            &NPUsage::none(),
            allow,
        )
        .unwrap()
    };
    let nps = |c: &FakeCaster| c.count(|call| matches!(call, Call::Use(CommandCard::NP(_))));
    let faces = |c: &FakeCaster| c.count(|call| matches!(call, Call::Use(CommandCard::Face(_))));

    click(false);
    assert_eq!(nps(&caster), 0);
    assert_eq!(faces(&caster), 3);
    assert_eq!(caster.count(|call| matches!(call, Call::CanSpam(_))), 0);

    click(true);
    assert_eq!(
        caster.count(|call| *call == Call::Use(CommandCard::NP(NP::A))),
        1
    );
    assert_eq!(faces(&caster), 6);
}

fn config(mode: CommandStartMode, brave_chains: Vec<BraveChainEnum>) -> BattleConfig {
    let mut config = battle::battle_config(scripts::prefs::execution_profile::ExecutionProfile {
        brave_chains,
        ..battle::test_execution_profile()
    });
    config.command_start_mode = mode;
    config
}

#[test]
fn servant_tracker_face_check_follows_the_policy() {
    let world = World::basic();
    let fgo = world.fgo();
    let card_count = config(CommandStartMode::CardCount, Vec::new());
    assert!(
        ServantTracker::new(&fgo, &card_count)
            .unwrap()
            .face_card_check_enabled()
    );
    let plain = config(CommandStartMode::Basic, Vec::new());
    assert!(
        !ServantTracker::new(&fgo, &plain)
            .unwrap()
            .face_card_check_enabled()
    );
    let chains = config(
        CommandStartMode::Basic,
        vec![BraveChainEnum::None, BraveChainEnum::Avoid],
    );
    let tracker = ServantTracker::new(&fgo, &chains).unwrap();
    assert!(tracker.face_card_check_enabled());
    assert_eq!(
        tracker.face_card_check.reason.map(|reason| reason.kind),
        Some(FaceCardReasonKind::BraveChains)
    );
}
