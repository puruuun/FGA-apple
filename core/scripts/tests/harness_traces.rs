#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

use automata::{AutomataError, ScriptAbortException};
use harness::{Candidate, Host};
use scripts::locations::location_error::LocationError;
use scripts::models::skill::Master;

fn check(name: &str) -> harness::Comparison {
    let (recipe, expected) = harness::scenario(name);
    assert_eq!(
        harness::frame_hashes(&recipe),
        harness::expected_hashes(name),
        "{name}: composed frames differ from Kotlin's"
    );
    let actual = harness::run(&recipe);
    let (kotlin, rust) = match harness::read_file(name, "candidates") {
        Some(text) => (
            harness::parse_candidates(&text),
            harness::battle_menu_candidates(&recipe),
        ),
        None => (Vec::new(), Vec::new()),
    };
    let comparison = harness::compare(&expected, &actual, &kotlin, &rust);
    for tie in &comparison.ties {
        println!("{name}: {tie}");
    }
    assert!(
        comparison.failures.is_empty(),
        "{name}: {} differences\n{}\nrust trace:\n{}",
        comparison.failures.len(),
        comparison.failures.join("\n"),
        actual.join("\n")
    );
    comparison
}

macro_rules! scenarios {
    ($($name:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let comparison = check(stringify!($name));
                assert!(comparison.ties.is_empty(), "{:?}", comparison.ties);
            }
        )*
    };
}

scenarios!(
    auto_choose_target,
    auto_choose_target_repeat,
    auto_choose_target_flat,
    auto_choose_target_wait_137,
    card_swap_icon,
    card_swap_icon_flat,
    partly_covered_targets,
    battle_menu_found,
    battle_menu_shifted,
    battle_menu_partly_covered,
    battle_menu_more_covered,
    battle_menu_two_candidates,
    battle_menu_below_similarity,
    battle_menu_not_found,
    battle_menu_near_flat,
);

#[test]
fn v_tie_tiny_20_1_f() {
    check("v_tie_tiny_20_1_f");
}

#[test]
fn v_tie_tiny_20_2_f() {
    assert!(!check("v_tie_tiny_20_2_f").ties.is_empty());
}

fn base() -> Vec<String> {
    [
        "0 screenshot a",
        "40000000 click 285,40 x1",
        "160000000 sleep 500000000",
        "660000000 click 1130,470 x1",
        "780000000 log DefaultMasterOffset",
        "= choose 2",
        "= swapScore A 0.9",
        "= end",
    ]
    .iter()
    .map(|line| line.to_string())
    .collect()
}

fn changed(edit: impl FnOnce(&mut Vec<String>)) -> Vec<String> {
    let mut lines = base();
    edit(&mut lines);
    lines
}

#[test]
fn the_comparator_reports_every_change_except_a_small_score_difference() {
    let reported = |actual: Vec<String>| !harness::differences(&base(), &actual).is_empty();

    assert!(!reported(base()));
    assert!(reported(changed(|l| l.swap(1, 3))));
    assert!(reported(changed(|l| {
        l.remove(2);
    })));
    assert!(reported(changed(
        |l| l[3] = "660000001 click 1130,470 x1".into()
    )));
    assert!(reported(changed(
        |l| l[4] = "780000000 log ServantEnteredSlot".into()
    )));
    assert!(reported(changed(|l| l[6] = "= swapScore A 0.92".into())));
    assert!(!reported(changed(|l| l[6] = "= swapScore A 0.905".into())));
    assert!(reported(changed(|l| l[5] = "= choose 3".into())));
}

fn candidate(x: i32, score: f64) -> Candidate {
    Candidate { x, y: 9, score }
}

#[test]
fn a_differing_position_is_a_tie_only_inside_the_band() {
    let expected = vec![
        "0 screenshot f".to_string(),
        "= locateMaster A 1798,620".to_string(),
    ];
    let actual = vec![
        "0 screenshot f".to_string(),
        "= locateMaster A 1900,620".to_string(),
    ];
    let frame = |list: Vec<Candidate>| vec![("f".to_string(), list)];

    let tie = harness::compare(
        &expected,
        &actual,
        &frame(vec![candidate(20, 0.999_999), candidate(80, 0.999_998)]),
        &frame(vec![candidate(80, 0.999_999), candidate(20, 0.999_998)]),
    );
    assert!(tie.failures.is_empty(), "{tie:?}");
    assert_eq!(tie.ties.len(), 1);

    let apart = harness::compare(
        &expected,
        &actual,
        &frame(vec![candidate(20, 0.99), candidate(80, 0.95)]),
        &frame(vec![candidate(80, 0.99), candidate(20, 0.95)]),
    );
    assert_eq!(apart.failures.len(), 1);
    assert!(apart.ties.is_empty());

    let same_position = harness::compare(
        &expected,
        &actual,
        &frame(vec![candidate(20, 0.999_999), candidate(80, 0.999_998)]),
        &frame(vec![candidate(20, 0.999_999), candidate(80, 0.999_998)]),
    );
    assert_eq!(same_position.failures.len(), 1);
}

fn finder_failure(fail: impl Fn(&Host, bool)) -> (LocationError, u32) {
    let (recipe, _) = harness::scenario("battle_menu_found");
    let host = Host::new(&recipe);
    harness::with_harness(&host, |r| {
        let master = &r.fgo.locations.battle.master;
        fail(r.host, true);
        let error = master.locate_master(Master::A).unwrap_err();
        let before = r.host.screenshots.get();
        fail(r.host, false);
        let found = master.locate_master(Master::A).unwrap();
        assert_eq!((found.x, found.y), (1798, 620));
        assert!(r.host.screenshots.get() > before);
        let after = r.host.screenshots.get();
        master.locate_master(Master::C).unwrap();
        assert_eq!(r.host.screenshots.get(), after);
        (error, before)
    })
}

#[test]
fn a_failed_screenshot_in_the_real_finder_reaches_master_locations_and_is_searched_again() {
    let (error, _) = finder_failure(|host, on| host.fail_screenshots.set(on));
    assert_eq!(
        error,
        LocationError::Automata(AutomataError::Platform("screenshot failed".to_string()))
    );
}

#[test]
fn an_exit_in_the_real_finder_reaches_master_locations_and_is_searched_again() {
    let (error, _) = finder_failure(|host, on| host.exit_requested.set(on));
    assert_eq!(
        error,
        LocationError::Automata(AutomataError::ScriptAbort(ScriptAbortException))
    );
}
