#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashSet;

use scripts::models::command_card::Face;
use scripts::models::team_slot::TeamSlot;
use scripts::modules::face_card_grouping::{self, Grouping};

const OWN: TeamSlot = TeamSlot::A;
const SUPPORT: TeamSlot = TeamSlot::D;

fn cards() -> Vec<Face> {
    Face::LIST.to_vec()
}

fn group(
    tagged: &[Face],
    support_on_field: bool,
    owned_on_field: &[TeamSlot],
    support_face_usable: bool,
    score: impl FnMut(Face, TeamSlot) -> f64,
) -> Grouping {
    face_card_grouping::group(
        &cards(),
        support_on_field.then_some(SUPPORT),
        tagged,
        owned_on_field,
        support_face_usable,
        score,
    )
}

fn get(result: &Grouping, servant: TeamSlot) -> Option<HashSet<Face>> {
    result
        .iter()
        .find(|(slot, _)| *slot == servant)
        .map(|(_, faces)| faces.iter().copied().collect())
}

fn set(faces: &[Face]) -> HashSet<Face> {
    faces.iter().copied().collect()
}

fn all_except(excluded: &[Face]) -> HashSet<Face> {
    cards()
        .into_iter()
        .filter(|face| !excluded.contains(face))
        .collect()
}

#[test]
fn tagged_cards_are_support_and_excluded_from_face_matching() {
    let cards = cards();
    let tagged = [cards[0], cards[1]];
    let result = group(&tagged, true, &[OWN], true, |_, _| 0.9);

    assert_eq!(get(&result, SUPPORT).unwrap(), set(&tagged));
    assert_eq!(get(&result, OWN).unwrap(), all_except(&tagged));
}

#[test]
fn an_identical_face_makes_the_support_face_unusable() {
    assert!(!face_card_grouping::support_face_usable(&[0.3, 0.99]));
    assert!(!face_card_grouping::support_face_usable(&[1.0]));
    assert!(face_card_grouping::support_face_usable(&[0.3, 0.98]));
    assert!(face_card_grouping::support_face_usable(&[]));
}

#[test]
fn unusable_support_face_is_not_a_candidate() {
    let result = group(&[], true, &[OWN], false, |_, servant| {
        if servant == SUPPORT { 0.9 } else { 0.6 }
    });

    assert!(get(&result, SUPPORT).unwrap().is_empty());
    assert_eq!(get(&result, OWN).unwrap(), set(&cards()));
}

#[test]
fn a_card_with_a_missed_tag_goes_to_the_support_when_its_face_matches_best() {
    let missed = cards()[2];
    let result = group(&[], true, &[OWN], true, |card, servant| {
        if card == missed && servant == SUPPORT {
            0.8
        } else if card == missed {
            0.6
        } else if servant == OWN {
            0.9
        } else {
            0.0
        }
    });

    assert_eq!(get(&result, SUPPORT).unwrap(), set(&[missed]));
    assert_eq!(get(&result, OWN).unwrap(), all_except(&[missed]));
}

#[test]
fn support_not_on_the_field_is_not_a_candidate() {
    let result = group(&[cards()[0]], false, &[OWN], true, |_, servant| {
        if servant == SUPPORT { 0.95 } else { 0.6 }
    });

    assert_eq!(get(&result, SUPPORT), None);
    assert_eq!(get(&result, OWN).unwrap(), set(&cards()));
}

#[test]
fn cards_under_the_threshold_stay_unassigned() {
    let result = group(&[], true, &[OWN], true, |_, _| 0.49);

    assert!(get(&result, SUPPORT).unwrap().is_empty());
    let keys: Vec<TeamSlot> = result.iter().map(|(slot, _)| *slot).collect();
    assert_eq!(keys, vec![SUPPORT]);
}

#[test]
fn the_best_score_wins_between_owned_servants() {
    let other = TeamSlot::B;
    let first = cards()[0];
    let result = group(&[], true, &[OWN, other], true, |card, servant| {
        if card == first && servant == other {
            0.8
        } else if servant == OWN {
            0.7
        } else {
            0.5
        }
    });

    assert_eq!(get(&result, other).unwrap(), set(&[first]));
    assert_eq!(get(&result, OWN).unwrap(), all_except(&[first]));
}

#[test]
fn best_score_reads_only_the_first_match_of_an_endless_sequence() {
    let endless = std::iter::once(1.0).chain(std::iter::repeat(0.0));
    assert_eq!(face_card_grouping::best_score(endless), 1.0);
    assert_eq!(face_card_grouping::best_score(std::iter::empty()), 0.0);
}
