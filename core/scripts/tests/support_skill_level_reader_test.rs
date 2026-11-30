#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/fakes.rs"]
mod fakes;

use std::time::Duration;

use automata::Region;
use fakes::{Event, FakeApi, World};
use scripts::locations::support_skill_layout::SupportSkillLayout;
use scripts::support_selection::support_bounds_finder::SupportBounds;
use scripts::support_selection::support_skill_level_reader::SupportSkillLevelReader;

#[test]
fn normal_and_append_use_three_and_five_separate_regions_and_all_required_levels_are_anded() {
    let row = Region::new(76, 408, 2356, 428).unwrap();
    let xs = |append| -> Vec<i32> {
        SupportSkillLayout::level_regions(row, append)
            .unwrap()
            .iter()
            .map(Region::x)
            .collect()
    };
    assert_eq!(xs(false), vec![1686, 1776, 1866]);
    assert_eq!(xs(true), vec![1686, 1761, 1836, 1911, 1986]);
    assert!(SupportSkillLevelReader::matches(
        &[false, true, true, true, true],
        &[false, true, true, true, true]
    ));
    assert!(!SupportSkillLevelReader::matches(
        &[true; 5],
        &[false, true, true, true, true]
    ));
    assert!(!SupportSkillLevelReader::matches(&[true; 5], &[true; 4]));
}

#[test]
fn real_level_reader_reuses_the_enclosing_snapshot_for_all_three_or_five_slots() {
    let world = World::new(
        2560,
        FakeApi {
            exists: Box::new(|_, tag, _| {
                assert_eq!(tag, "SkillTen");
                true
            }),
            ..FakeApi::default()
        },
        fakes::prefs(|_| {}),
    );
    let first = SupportBounds {
        region: Region::new(76, 408, 2356, 428).unwrap(),
    };
    let reader = SupportSkillLevelReader::new();
    for append in [false, true] {
        world.api.events.borrow_mut().clear();
        let values = reader.read(&world.fgo(), first, append).unwrap();
        assert_eq!(values, vec![true; if append { 5 } else { 3 }]);
        let captured: Vec<Region> = world
            .api
            .events
            .borrow()
            .iter()
            .map(|event| match event {
                Event::Exists(region, _, timeout) => {
                    assert_eq!(*timeout, Duration::ZERO);
                    *region
                }
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            captured,
            SupportSkillLayout::level_regions(first.region, append).unwrap()
        );
    }
}
