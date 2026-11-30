#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;

use battle::{faces, lineup1, lineup2};
use scripts::enums::brave_chain_enum::BraveChainEnum;
use scripts::kotlin::LinkedSet;
use scripts::models::command_card::{Face, NP};
use scripts::models::np_usage::NPUsage;
use scripts::modules::apply_brave_chains::ApplyBraveChains;

fn np_usage(np: NP) -> NPUsage {
    let mut nps = LinkedSet::new();
    nps.insert(np);
    NPUsage::new(nps, 0)
}

fn should_return_same(mode: BraveChainEnum) {
    let brave_chains = ApplyBraveChains::new();

    let cards = lineup1();
    let picked = brave_chains
        .pick(&cards, mode, false, &NPUsage::none())
        .unwrap();

    assert_eq!(faces(&picked), faces(&cards));
}

#[test]
fn ignore_brave_chains() {
    should_return_same(BraveChainEnum::None);
}

fn just_rearrange(mode: BraveChainEnum) {
    let brave_chains = ApplyBraveChains::new();

    let cards = lineup1();
    let picked = faces(
        &brave_chains
            .pick(&cards, mode, true, &NPUsage::none())
            .unwrap(),
    );

    assert_eq!(picked, vec![Face::A, Face::C, Face::B, Face::D, Face::E]);
}

#[test]
fn ignore_brave_chains_rearrange() {
    just_rearrange(BraveChainEnum::None);
}

#[test]
fn brave_chains_but_no_np() {
    should_return_same(BraveChainEnum::WithNP);
}

#[test]
fn brave_chains_rearrange_but_no_np() {
    just_rearrange(BraveChainEnum::WithNP);
}

#[test]
fn brave_chains_with1_matching_card() {
    let picked = faces(
        &ApplyBraveChains::new()
            .pick(&lineup1(), BraveChainEnum::WithNP, false, &np_usage(NP::A))
            .unwrap(),
    );

    assert_eq!(picked, vec![Face::B, Face::A, Face::C, Face::D, Face::E]);
}

#[test]
fn brave_chains_rearrange_with1_matching_card() {
    let picked = faces(
        &ApplyBraveChains::new()
            .pick(&lineup1(), BraveChainEnum::WithNP, true, &np_usage(NP::A))
            .unwrap(),
    );

    assert_eq!(picked, vec![Face::A, Face::B, Face::C, Face::D, Face::E]);
}

#[test]
fn brave_chains_with2_matching_cards() {
    let picked = faces(
        &ApplyBraveChains::new()
            .pick(&lineup1(), BraveChainEnum::WithNP, false, &np_usage(NP::B))
            .unwrap(),
    );

    assert_eq!(picked, vec![Face::A, Face::E, Face::B, Face::C, Face::D]);
}

#[test]
fn brave_chains_rearrange_with2_matching_cards() {
    let picked = faces(
        &ApplyBraveChains::new()
            .pick(&lineup1(), BraveChainEnum::WithNP, true, &np_usage(NP::B))
            .unwrap(),
    );

    assert_eq!(picked, vec![Face::E, Face::A, Face::B, Face::C, Face::D]);
}

#[test]
fn avoid_brave_chains3_diff_cards() {
    let picked = faces(
        &ApplyBraveChains::new()
            .pick(&lineup1(), BraveChainEnum::Avoid, false, &NPUsage::none())
            .unwrap(),
    );

    assert_eq!(picked, vec![Face::A, Face::B, Face::C, Face::E, Face::D]);
}

#[test]
fn avoid_brave_chains_rearrange3_diff_cards() {
    just_rearrange(BraveChainEnum::Avoid);
}

#[test]
fn avoid_brave_chains_with2_diff_cards() {
    let picked = faces(
        &ApplyBraveChains::new()
            .pick(&lineup2(), BraveChainEnum::Avoid, false, &NPUsage::none())
            .unwrap(),
    );

    assert_eq!(picked, vec![Face::A, Face::B, Face::E, Face::C, Face::D]);
}

#[test]
fn avoid_brave_chains_rearrange_with2_diff_cards() {
    let picked = faces(
        &ApplyBraveChains::new()
            .pick(&lineup2(), BraveChainEnum::Avoid, true, &NPUsage::none())
            .unwrap(),
    );

    assert_eq!(picked, vec![Face::A, Face::B, Face::E, Face::C, Face::D]);
}
