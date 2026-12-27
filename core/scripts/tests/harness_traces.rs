#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

use automata::{AutomataError, Match, ScriptAbortException};
use harness::{Candidate, Candidates, HarnessAssets, Host};
use scripts::enums::game_server_enum::GameServer;
use scripts::image_loader::ImageLoader;
use scripts::locations::api_battle_menu_finder::ApiBattleMenuFinder;
use scripts::locations::location_error::LocationError;
use scripts::locations::master_locations::{BattleMenuFinder, MasterLocations};
use scripts::models::skill::Master;

struct Inputs {
    expected: Vec<String>,
    actual: Vec<String>,
    kotlin: Candidates,
    rust: Candidates,
    kotlin_close: Candidates,
    rust_close: Candidates,
    recipe: String,
}

fn inputs(name: &str) -> Inputs {
    let (recipe, expected) = harness::scenario(name);
    let actual = harness::run(&recipe);
    let (kotlin, rust) = match harness::read_file(name, "candidates") {
        Some(text) => (
            harness::parse_candidates(&text),
            harness::battle_menu_candidates(&recipe),
        ),
        None => (Vec::new(), Vec::new()),
    };
    let (kotlin_close, rust_close) = match harness::read_file(name, "close_candidates") {
        Some(text) => (
            harness::parse_candidates(&text),
            harness::close_candidates(&recipe),
        ),
        None => (Vec::new(), Vec::new()),
    };
    Inputs {
        expected,
        actual,
        kotlin,
        rust,
        kotlin_close,
        rust_close,
        recipe,
    }
}

fn compare_with(inputs: &Inputs, actual: &[String]) -> harness::Comparison {
    let menu = harness::battle_menu_derivations(&inputs.recipe);
    let close = harness::close_derivations(&inputs.recipe);
    harness::compare_searches(
        &inputs.expected,
        actual,
        &[
            harness::Search {
                kotlin: &inputs.kotlin,
                rust: &inputs.rust,
                derive: &menu,
                clicks: &harness::MENU_CLICKS,
                once: true,
            },
            harness::Search {
                kotlin: &inputs.kotlin_close,
                rust: &inputs.rust_close,
                derive: &close,
                clicks: &harness::CLOSE_CLICKS,
                once: false,
            },
        ],
    )
}

fn check(name: &str) -> harness::Comparison {
    let (recipe, _) = harness::scenario(name);
    assert_eq!(
        harness::frame_hashes(&recipe),
        harness::expected_hashes(name),
        "{name}: composed frames differ from Kotlin's"
    );
    let inputs = inputs(name);
    let comparison = compare_with(&inputs, &inputs.actual);
    for tie in &comparison.ties {
        println!("{name}: {tie}");
    }
    assert!(
        comparison.failures.is_empty(),
        "{name}: {} differences\n{}\nrust trace:\n{}",
        comparison.failures.len(),
        comparison.failures.join("\n"),
        inputs.actual.join("\n")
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
    servant_tracker_faces,
    servant_tracker_change,
    servant_tracker_flat,
    servant_tracker_near_flat,
    stage_tracker,
    stage_tracker_new,
    stage_tracker_flat,
    stage_tracker_near_flat,
    card_parser,
    card_parser_flat,
    servant_tracker_face_near_tie,
    servant_tracker_support_change,
    servant_tracker_order,
    stage_tracker_new_dark,
    servant_tracker_support_duplicate,
    servant_tracker_exist_cover,
    stage_tracker_new_snapshot,
    stage_tracker_similarity_95,
    stage_tracker_similarity_70,
    card_parser_affinity_edges,
    card_parser_affinity_outside,
    stage_tracker_new_threshold,
    servant_tracker_face_thresholds,
    battle_three_waves,
    caster_animation,
    command_spell,
    command_spell_out,
    direct_cards,
    master_skills_found,
    master_skills_not_found,
    np_spam_brave,
    shuffle_close_flat,
    shuffle_until_max_stop,
    shuffle_until_met,
    shuffle_until_shortage,
    skill_spam,
    skill_targets,
    skill_targets_no_a,
    skill_targets_no_c,
    caster_melusine_animation,
    command_hand_slow,
    command_hand_timeouts,
    caster_melusine_b,
    battle_loop_three_waves,
    battle_card_priority_per_wave,
    battle_np_brave_chain,
    battle_master_skills_found,
    battle_master_skills_found_2622x1206,
    battle_master_skills_found_2400x1080,
    battle_servant_skills_2622x1206,
    battle_servant_skills_2400x1080,
    battle_master_skills_not_found,
    battle_skill_targets,
    battle_auto_choose_target,
    battle_plug_suit_shuffle,
    battle_hakuno_shuffle_skips_plug_suit,
    battle_card_swap,
    battle_stunned,
    battle_exit_requested,
    battle_stop_after_this_run,
    battle_limit_runs,
    battle_abandon_run,
    battle_out_of_command_spells,
    battle_direct_cards_unavailable,
    battle_skill_command_parse_error,
    battle_card_priority_parse_error,
    battle_shuffle_until_unmet,
    battle_shuffle_until_return_failed,
    battle_idle_flat,
    battle_stop_after_this_run_cleared_at_start,
    battle_skill_spam,
    battle_limit_runs_zero,
    battle_card_priority_per_turn,
);

#[test]
fn battle_tie_master_skill() {
    assert_eq!(check("battle_tie_master_skill").ties.len(), 2);
}

#[test]
fn v_tie_master_skill() {
    assert_eq!(check("v_tie_master_skill").ties.len(), 2);
}

#[test]
fn inside_a_tie_only_a_tap_derived_from_each_sides_own_candidate_is_excused() {
    let tie = inputs("v_tie_master_skill");
    assert_eq!(tie.actual[5], "40000000 click 1190,320 x1");
    assert_eq!(tie.actual[7], "1660000000 click 909,310 x1");
    assert!(compare_with(&tie, &tie.actual).failures.is_empty());

    for (index, line) in [
        (5, "40000000 click 1191,320 x1"),
        (5, "40000000 click 1190,321 x1"),
        (5, "40000001 click 1190,320 x1"),
        (5, "40000000 click 1190,320 x2"),
        (5, "40000000 click 909,310 x1"),
        (7, "1660000000 click 1190,320 x1"),
        (7, "1660000000 click 1079,310 x1"),
        (7, "1660000000 click 910,310 x1"),
    ] {
        let comparison = compare_with(&tie, &with_line(&tie.actual, index, line));
        assert!(!comparison.failures.is_empty(), "{line} was excused");
    }

    for (index, line) in [
        (5, "40000000 click 1131,320 x1"),
        (7, "1660000000 click 850,310 x1"),
    ] {
        let changed = Inputs {
            expected: with_line(&tie.expected, index, line),
            ..inputs("v_tie_master_skill")
        };
        let comparison = compare_with(&changed, &tie.actual);
        assert!(!comparison.failures.is_empty(), "kotlin {line} was excused");
    }
}

#[test]
fn a_tap_in_an_untied_frame_is_never_excused() {
    let found = inputs("master_skills_found");
    let index = found
        .actual
        .iter()
        .position(|line| line.ends_with(" click 1180,320 x1"))
        .unwrap();
    let moved = found.actual[index].replace("1180,320", "1181,320");
    let comparison = compare_with(&found, &with_line(&found.actual, index, &moved));
    assert_eq!(comparison.failures.len(), 1);
}

#[test]
fn the_tap_derivations_reproduce_kotlins_taps_from_kotlins_first_candidate() {
    let found = inputs("master_skills_found");
    let menu = harness::battle_menu_derivations(&found.recipe);
    let first = &found.kotlin[0].1[0];
    assert_eq!(
        menu("click masterSkillOpenClick", first).as_deref(),
        Some("1180,320")
    );
    assert_eq!(
        menu("click locateMaster A", first).as_deref(),
        Some("899,310")
    );
    assert_eq!(
        menu("click locateMaster B", first).as_deref(),
        Some("989,310")
    );
    assert_eq!(
        menu("click locateMaster C", first).as_deref(),
        Some("1069,310")
    );
    assert!(
        found
            .expected
            .iter()
            .any(|l| l.ends_with(" click 1069,310 x1"))
    );
    assert_eq!(menu("click locateMaster D", first), None);
    assert_eq!(menu("click close", first), None);

    let shortage = inputs("shuffle_until_shortage");
    let close = harness::close_derivations(&shortage.recipe);
    let frame = shortage
        .kotlin_close
        .iter()
        .find(|(name, _)| name == "shortage")
        .unwrap();
    let tap = close("click close", &frame.1[0]).unwrap();
    assert!(
        shortage
            .expected
            .iter()
            .any(|line| line.ends_with(&format!(" click {tap} x1"))),
        "{tap}"
    );
    assert_eq!(close("click masterSkillOpenClick", &frame.1[0]), None);
}

fn close_tie(
    tap: &str,
    kotlin: Vec<Candidate>,
    rust: Vec<Candidate>,
    clicks: &[&str],
) -> harness::Comparison {
    let shortage = inputs("shuffle_until_shortage");
    let index = shortage
        .expected
        .iter()
        .position(|line| line == "3640000000 click 640,562 x1")
        .unwrap();
    let actual = with_line(
        &shortage.expected,
        index,
        &format!("3640000000 click {tap} x1"),
    );
    let frame = |list: Vec<Candidate>| -> Candidates {
        shortage
            .kotlin_close
            .iter()
            .map(|(name, found)| {
                if name == "shortage" {
                    (name.clone(), list.clone())
                } else {
                    (name.clone(), found.clone())
                }
            })
            .collect()
    };
    let (kotlin, rust) = (frame(kotlin), frame(rust));
    let close = harness::close_derivations(&shortage.recipe);
    harness::compare_searches(
        &shortage.expected,
        &actual,
        &[harness::Search {
            kotlin: &kotlin,
            rust: &rust,
            derive: &close,
            clicks,
            once: false,
        }],
    )
}

fn at(x: i32, score: f64) -> Candidate {
    Candidate { x, y: 14, score }
}

#[test]
fn a_close_tap_tie_is_judged_with_the_production_close_derivation() {
    let tied = || {
        (
            vec![at(25, 0.999_999_2), at(27, 0.999_999_0)],
            vec![at(27, 0.999_999_2), at(25, 0.999_999_0)],
        )
    };
    let (k, r) = tied();
    let excused = close_tie("642,562", k, r, &harness::CLOSE_CLICKS);
    assert!(
        excused.failures.is_empty() && excused.ties.len() == 1,
        "{excused:?}"
    );
    for tap in ["641,562", "643,562", "642,563", "640,562x"] {
        let (k, r) = tied();
        assert!(
            !close_tie(tap, k, r, &harness::CLOSE_CLICKS)
                .failures
                .is_empty(),
            "{tap} was excused"
        );
    }
    let (k, r) = tied();
    assert_eq!(
        close_tie("642,562", k, r, &harness::MENU_CLICKS)
            .failures
            .len(),
        1
    );
    assert_eq!(
        close_tie("642,562", Vec::new(), Vec::new(), &harness::CLOSE_CLICKS)
            .failures
            .len(),
        1
    );
    let apart = close_tie(
        "642,562",
        vec![at(25, 0.99), at(27, 0.95)],
        vec![at(27, 0.99), at(25, 0.95)],
        &harness::CLOSE_CLICKS,
    );
    assert_eq!(apart.failures.len(), 1);
}

#[test]
fn taps_of_one_step_must_all_come_from_each_sides_own_candidate() {
    let tie = inputs("v_tie_master_skill");
    assert_eq!(tie.expected[5], "40000000 click 1130,320 x1");
    assert_eq!(tie.expected[7], "1660000000 click 849,310 x1");

    let rust_mixed = with_line(&tie.actual, 5, "40000000 click 1130,320 x1");
    let comparison = compare_with(&tie, &rust_mixed);
    assert!(!comparison.failures.is_empty(), "{comparison:?}");

    let kotlin_mixed = Inputs {
        expected: with_line(&tie.expected, 7, "1660000000 click 909,310 x1"),
        ..inputs("v_tie_master_skill")
    };
    let comparison = compare_with(&kotlin_mixed, &tie.actual);
    assert!(!comparison.failures.is_empty(), "{comparison:?}");
}

#[test]
fn rust_close_candidates_are_kotlins_positions_with_close_scores() {
    for name in ["shuffle_until_shortage", "shuffle_close_flat"] {
        let i = inputs(name);
        assert!(!i.kotlin_close.is_empty(), "{name}");
        assert_eq!(i.kotlin_close.len(), i.rust_close.len(), "{name}");
        for ((kf, kl), (rf, rl)) in i.kotlin_close.iter().zip(&i.rust_close) {
            assert_eq!(kf, rf, "{name}");
            assert_eq!(kl.len(), rl.len(), "{name} {kf}");
            for c in kl {
                let other = rl.iter().find(|o| (o.x, o.y) == (c.x, c.y)).unwrap();
                assert!(
                    (c.score - other.score).abs() <= harness::SCORE_TOLERANCE,
                    "{name} {kf}"
                );
            }
        }
    }
}

#[test]
fn v_tie_tiny_20_1_f() {
    check("v_tie_tiny_20_1_f");
}

#[test]
fn v_tie_tiny_20_2_f_skills() {
    assert_eq!(check("v_tie_tiny_20_2_f_skills").ties.len(), 4);
}

#[test]
fn a_tied_step_with_an_unknown_argument_or_extra_token_is_not_excused() {
    let tie = inputs("v_tie_tiny_20_2_f_skills");
    let derive = harness::battle_menu_derivations(&tie.recipe);
    for (from, to) in [
        ("= locateMaster B ", "= locateMaster B junk "),
        ("= locateMaster B ", "= locateMaster D "),
        ("= masterSkillOpenClick ", "= masterSkillOpenClick junk "),
        ("= stageCountRegion ", "= stageCountRegion junk "),
    ] {
        let edit = |lines: &[String]| -> Vec<String> {
            lines
                .iter()
                .map(|line| line.replacen(from, to, 1))
                .collect()
        };
        let comparison = harness::compare(
            &edit(&tie.expected),
            &edit(&tie.actual),
            &tie.kotlin,
            &tie.rust,
            &derive,
        );
        assert!(!comparison.failures.is_empty(), "{to} was excused");
    }
}

#[test]
fn v_tie_tiny_20_2_f() {
    assert_eq!(check("v_tie_tiny_20_2_f").ties.len(), 2);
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
    assert!(reported(changed(|l| {
        l.pop();
    })));
    assert!(reported(changed(|l| l.push("= end".into()))));
}

fn tie_inputs() -> Inputs {
    inputs("v_tie_tiny_20_2_f")
}

fn with_line(lines: &[String], index: usize, line: &str) -> Vec<String> {
    let mut changed = lines.to_vec();
    changed[index] = line.to_string();
    changed
}

#[test]
fn inside_a_tie_only_the_value_derived_from_the_other_candidate_is_excused() {
    let tie = tie_inputs();
    assert_eq!(tie.actual[1], "= locateMaster A 1818,620");
    assert!(compare_with(&tie, &tie.actual).failures.is_empty());

    for (index, line) in [
        (1, "= locateMaster A 5,5"),
        (1, "= locateMaster A 1819,620"),
        (1, "= locateMaster B 1818,620"),
        (1, "= error boom"),
        (2, "= stageCountRegion 1742,23,34,53"),
        (2, "= stageCountRegion 1743,23,33,53"),
    ] {
        let comparison = compare_with(&tie, &with_line(&tie.actual, index, line));
        assert!(!comparison.failures.is_empty(), "{line} was excused");
    }

    for (index, line) in [
        (1, "= locateMaster A 5,5"),
        (2, "= stageCountRegion 1622,23,34,53"),
    ] {
        let expected = with_line(&tie.expected, index, line);
        let derive = harness::battle_menu_derivations(&tie.recipe);
        let comparison = harness::compare(&expected, &tie.actual, &tie.kotlin, &tie.rust, &derive);
        assert!(!comparison.failures.is_empty(), "kotlin {line} was excused");
    }

    let mut extra_expected = tie.expected.clone();
    let mut extra_actual = tie.actual.clone();
    let end = extra_expected.len() - 1;
    for (e, a) in [
        ("= choose 2", "= choose 3"),
        ("= swapScore A 0.9", "= swapScore A 0.5"),
        ("= swapPresent A true", "= swapPresent A false"),
    ] {
        extra_expected.insert(end, e.to_string());
        extra_actual.insert(end, a.to_string());
    }
    let derive = harness::battle_menu_derivations(&tie.recipe);
    let comparison = harness::compare(
        &extra_expected,
        &extra_actual,
        &tie.kotlin,
        &tie.rust,
        &derive,
    );
    assert_eq!(comparison.failures.len(), 3, "{comparison:?}");
}

fn candidate(x: i32, score: f64) -> Candidate {
    Candidate { x, y: 9, score }
}

fn locate(x: i32) -> String {
    format!("= locateMaster A {x},620")
}

fn simple_derive(step: &str, c: &Candidate) -> Option<String> {
    (step == "locateMaster A").then(|| format!("{},620", c.x))
}

#[test]
fn a_tie_needs_different_choices_inside_the_band_on_at_least_one_side() {
    let expected = vec!["0 screenshot f".to_string(), locate(20)];
    let actual = vec!["0 screenshot f".to_string(), locate(80)];
    let frame = |list: Vec<Candidate>| vec![("f".to_string(), list)];
    let compare = |kotlin: Vec<Candidate>, rust: Vec<Candidate>| {
        harness::compare(
            &expected,
            &actual,
            &frame(kotlin),
            &frame(rust),
            &simple_derive,
        )
    };

    let both = compare(
        vec![candidate(20, 0.999_999), candidate(80, 0.999_998)],
        vec![candidate(80, 0.999_999), candidate(20, 0.999_998)],
    );
    assert!(both.failures.is_empty() && both.ties.len() == 1, "{both:?}");

    let kotlin_side_only = compare(
        vec![candidate(20, 0.999_999), candidate(80, 0.999_995)],
        vec![candidate(80, 1.0), candidate(20, 0.98)],
    );
    assert!(
        kotlin_side_only.failures.is_empty() && kotlin_side_only.ties.len() == 1,
        "{kotlin_side_only:?}"
    );

    let rust_side_only = compare(
        vec![candidate(20, 1.0), candidate(80, 0.98)],
        vec![candidate(80, 0.999_999), candidate(20, 0.999_995)],
    );
    assert!(
        rust_side_only.failures.is_empty() && rust_side_only.ties.len() == 1,
        "{rust_side_only:?}"
    );

    let apart = compare(
        vec![candidate(20, 0.99), candidate(80, 0.95)],
        vec![candidate(80, 0.99), candidate(20, 0.95)],
    );
    assert_eq!(apart.failures.len(), 1);

    let same_position = compare(
        vec![candidate(20, 0.999_999), candidate(80, 0.999_998)],
        vec![candidate(20, 0.999_999), candidate(80, 0.999_998)],
    );
    assert_eq!(same_position.failures.len(), 1);
}

#[test]
fn a_tie_is_judged_on_the_frame_of_the_last_screenshot() {
    let expected = vec![
        "0 screenshot a".to_string(),
        "40000000 screenshot f".to_string(),
        locate(20),
    ];
    let actual = vec![
        "0 screenshot a".to_string(),
        "40000000 screenshot f".to_string(),
        locate(80),
    ];
    let candidates = |tied: Vec<Candidate>| {
        vec![
            (
                "a".to_string(),
                vec![candidate(50, 0.99), candidate(51, 0.6)],
            ),
            ("f".to_string(), tied),
        ]
    };
    let comparison = harness::compare(
        &expected,
        &actual,
        &candidates(vec![candidate(20, 0.999_999), candidate(80, 0.999_998)]),
        &candidates(vec![candidate(80, 0.999_999), candidate(20, 0.999_998)]),
        &simple_derive,
    );
    assert!(comparison.failures.is_empty(), "{comparison:?}");
    assert_eq!(comparison.ties.len(), 1);
}

#[test]
fn a_non_result_line_inside_a_tie_frame_always_fails() {
    let expected = vec!["0 screenshot f".to_string(), "40000000 log 20".to_string()];
    let actual = vec!["0 screenshot f".to_string(), "40000000 log 80".to_string()];
    let frame = |list: Vec<Candidate>| vec![("f".to_string(), list)];
    let comparison = harness::compare(
        &expected,
        &actual,
        &frame(vec![candidate(20, 0.999_999), candidate(80, 0.999_998)]),
        &frame(vec![candidate(80, 0.999_999), candidate(20, 0.999_998)]),
        &|_: &str, c: &Candidate| Some(format!("{}", c.x)),
    );
    assert_eq!(comparison.failures.len(), 1);
}

#[test]
fn rust_candidates_are_kotlins_positions_with_close_scores() {
    for name in [
        "battle_menu_found",
        "battle_menu_shifted",
        "battle_menu_partly_covered",
        "battle_menu_more_covered",
        "battle_menu_two_candidates",
        "battle_menu_below_similarity",
        "battle_menu_not_found",
        "battle_menu_near_flat",
        "v_tie_tiny_20_1_f",
        "v_tie_tiny_20_2_f",
        "battle_master_skills_found_2622x1206",
        "battle_master_skills_found_2400x1080",
        "battle_servant_skills_2622x1206",
        "battle_servant_skills_2400x1080",
    ] {
        let i = inputs(name);
        assert_eq!(i.kotlin.len(), i.rust.len(), "{name}");
        for ((kf, kl), (rf, rl)) in i.kotlin.iter().zip(&i.rust) {
            assert_eq!(kf, rf, "{name}");
            assert_eq!(kl.len(), rl.len(), "{name} {kf}");
            let mut k: Vec<(i32, i32)> = kl.iter().map(|c| (c.x, c.y)).collect();
            let mut r: Vec<(i32, i32)> = rl.iter().map(|c| (c.x, c.y)).collect();
            k.sort_unstable();
            r.sort_unstable();
            assert_eq!(k, r, "{name} {kf}");
            for c in kl {
                let other = rl.iter().find(|o| (o.x, o.y) == (c.x, c.y)).unwrap();
                assert!(
                    (c.score - other.score).abs() <= harness::SCORE_TOLERANCE,
                    "{name}"
                );
            }
        }
    }
}

fn finder_failure(fail: impl Fn(&Host, bool)) -> LocationError {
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
        error
    })
}

#[test]
fn a_failed_screenshot_in_the_real_finder_reaches_master_locations_and_is_searched_again() {
    assert_eq!(
        finder_failure(|host, on| host.fail_screenshots.set(on)),
        LocationError::Automata(AutomataError::Platform("screenshot failed".to_string()))
    );
}

#[test]
fn an_exit_in_the_real_finder_reaches_master_locations_and_is_searched_again() {
    assert_eq!(
        finder_failure(|host, on| host.exit_requested.set(on)),
        LocationError::Automata(AutomataError::ScriptAbort(ScriptAbortException))
    );
}

#[test]
fn a_missing_battle_menu_template_reaches_master_locations() {
    let (recipe, _) = harness::scenario("battle_menu_found");
    let host = Host::new(&recipe);
    harness::with_harness(&host, |r| {
        let empty = ImageLoader::new(
            HarnessAssets::at(harness::core_dir().join("testdata/synthetic/harness/missing")),
            || GameServer::Kr,
            || false,
        );
        let master = MasterLocations::new(
            r.transforms.clone(),
            Box::new(ApiBattleMenuFinder::new(r.fgo.api, &empty, r.fgo.messages)),
        )
        .unwrap();
        assert!(matches!(
            master.locate_master(Master::A),
            Err(LocationError::Automata(AutomataError::Platform(_)))
        ));
    });
}

#[test]
fn find_battle_menu_returns_the_match_or_none_on_an_error() {
    let (recipe, _) = harness::scenario("battle_menu_found");
    let host = Host::new(&recipe);
    harness::with_harness(&host, |r| {
        let finder = ApiBattleMenuFinder::new(r.fgo.api, &r.host.images, r.fgo.messages);
        let search = r
            .fgo
            .locations
            .battle
            .master
            .battle_menu_search_region()
            .unwrap();
        let tried: Option<Match> = finder.try_find_battle_menu(search).unwrap();
        let found = finder.find_battle_menu(search);
        assert!(found.is_some());
        assert_eq!(found, tried);
        r.host.fail_screenshots.set(true);
        assert_eq!(finder.find_battle_menu(search), None);
    });
}

#[test]
fn servant_tracker_face_tie() {
    assert_eq!(check("servant_tracker_face_tie").ties.len(), 1);
}

fn face_tie_inputs() -> (Inputs, usize, usize) {
    let tie = inputs("servant_tracker_face_tie");
    let group = tie
        .actual
        .iter()
        .position(|line| line.starts_with("= groupFaces "))
        .unwrap();
    let reading = tie
        .actual
        .iter()
        .position(|line| line.contains(" log FaceCardReadings "))
        .unwrap();
    (tie, group, reading)
}

fn compare_lines(expected: &[String], actual: &[String]) -> harness::Comparison {
    harness::compare(
        expected,
        actual,
        &Vec::new(),
        &Vec::new(),
        &harness::no_derivation,
    )
}

fn with_scores(line: &str, a: &str, b: &str) -> String {
    let (at, rest) = line.split_once(" log FaceCardReadings ").unwrap();
    let (_, support) = rest.rsplit_once(" support=").unwrap();
    let cards: Vec<String> = ["A", "B", "C", "D", "E"]
        .iter()
        .map(|card| format!("{card}/-/A={a},B={b},C=0.0"))
        .collect();
    format!(
        "{at} log FaceCardReadings {} support={support}",
        cards.join(" ")
    )
}

#[test]
fn a_face_tie_excuses_only_owners_whose_scores_are_inside_the_band() {
    let (tie, group, reading) = face_tie_inputs();
    assert_eq!(tie.expected[group], "= groupFaces B:ABCDE");
    assert_eq!(tie.actual[group], "= groupFaces A:ABCDE");
    let excused = compare_lines(&tie.expected, &tie.actual);
    assert!(
        excused.failures.is_empty() && excused.ties.len() == 1,
        "{excused:?}"
    );

    for value in [
        "= groupFaces C:ABCDE",
        "= groupFaces A:ABCD",
        "= groupFaces A:ABCDE B:E",
        "= groupFaces A:ABCD B:E C:",
        "= groupFaces -",
    ] {
        let comparison = compare_lines(&tie.expected, &with_line(&tie.actual, group, value));
        assert!(!comparison.failures.is_empty(), "{value} was excused");
    }

    let kotlin_apart = with_line(
        &tie.expected,
        reading,
        &with_scores(&tie.expected[reading], "0.9998", "1.0"),
    );
    let rust_apart = with_line(
        &tie.actual,
        reading,
        &with_scores(&tie.actual[reading], "0.9999999403953552", "0.9998"),
    );
    assert!(
        !compare_lines(&kotlin_apart, &rust_apart)
            .failures
            .is_empty()
    );
    assert!(
        !compare_lines(&kotlin_apart, &tie.actual)
            .failures
            .is_empty()
    );
    assert!(
        !compare_lines(&tie.expected, &rust_apart)
            .failures
            .is_empty()
    );

    let case = |kotlin: (&str, &str, &str), rust: (&str, &str, &str)| {
        let side = |lines: &[String], (value, a, b): (&str, &str, &str)| {
            with_line(
                &with_line(lines, reading, &with_scores(&lines[reading], a, b)),
                group,
                &format!("= groupFaces {value}"),
            )
        };
        compare_lines(&side(&tie.expected, kotlin), &side(&tie.actual, rust))
    };
    for (kotlin, rust) in [
        (("A:ABCDE", "1.0", "0.999997"), ("B:ABCDE", "0.996", "1.0")),
        (("B:ABCDE", "0.996", "1.0"), ("A:ABCDE", "1.0", "0.999997")),
        (("A:AB", "1.0", "1.0"), ("B:BA", "1.0", "1.0")),
        (("A:AC B:B", "1.0", "1.0"), ("B:BC A:A", "1.0", "1.0")),
        (("A:AC B:BD", "1.0", "1.0"), ("A:A B:DBC", "1.0", "1.0")),
    ] {
        let comparison = case(kotlin, rust);
        assert!(
            !comparison.failures.is_empty(),
            "{kotlin:?} {rust:?} was excused"
        );
    }
    for (kotlin, rust) in [
        (
            ("A:ABCDE", "1.0", "0.999997"),
            ("B:ABCDE", "0.999999", "1.0"),
        ),
        (("A:AB", "1.0", "1.0"), ("B:AB", "1.0", "1.0")),
        (("A:AC B:B", "1.0", "1.0"), ("A:A B:BC", "1.0", "1.0")),
        (("A:AC B:BD", "1.0", "1.0"), ("A:A B:BCD", "1.0", "1.0")),
    ] {
        let comparison = case(kotlin, rust);
        assert!(
            comparison.failures.is_empty() && comparison.ties.len() == 1,
            "{kotlin:?} {rust:?} {comparison:?}"
        );
    }

    let rust_not_its_best = with_line(
        &tie.actual,
        reading,
        &with_scores(&tie.actual[reading], "0.9999999403953552", "0.99999995"),
    );
    assert!(
        !compare_lines(&tie.expected, &rust_not_its_best)
            .failures
            .is_empty()
    );
    let kotlin_not_its_best = with_line(
        &tie.expected,
        reading,
        &with_scores(&tie.expected[reading], "1.0", "0.9999998211860657"),
    );
    assert!(
        !compare_lines(&kotlin_not_its_best, &tie.actual)
            .failures
            .is_empty()
    );

    let belongs = tie
        .actual
        .iter()
        .position(|line| line.ends_with(" log CardsBelongToServant"))
        .unwrap();
    let other_line = tie.actual[belongs].replace("CardsBelongToServant", "ServantEnteredSlot");
    let other = compare_lines(&tie.expected, &with_line(&tie.actual, belongs, &other_line));
    assert!(
        other.failures.len() == 1 && other.ties.len() == 1,
        "{other:?}"
    );

    let renamed = |lines: &[String]| -> Vec<String> {
        lines
            .iter()
            .map(|line| line.replacen("= groupFaces ", "= parse ", 1))
            .collect()
    };
    assert!(
        !compare_lines(&renamed(&tie.expected), &renamed(&tie.actual))
            .failures
            .is_empty()
    );
}

#[test]
fn face_card_readings_differ_only_by_small_scores() {
    let base = "5 log FaceCardReadings A/0.8/A=0.9,B=0.1 B/-/A=0.2,B=0.95".to_string();
    let reported = |line: &str| {
        !compare_lines(std::slice::from_ref(&base), &[line.to_string()])
            .failures
            .is_empty()
    };
    assert!(!reported(&base));
    assert!(!reported(
        "5 log FaceCardReadings A/0.805/A=0.905,B=0.1 B/-/A=0.2,B=0.95"
    ));
    assert!(reported(
        "5 log FaceCardReadings A/0.8/A=0.92,B=0.1 B/-/A=0.2,B=0.95"
    ));
    assert!(reported(
        "5 log FaceCardReadings A/0.82/A=0.9,B=0.1 B/-/A=0.2,B=0.95"
    ));
    assert!(reported(
        "5 log FaceCardReadings A/-/A=0.9,B=0.1 B/-/A=0.2,B=0.95"
    ));
    assert!(reported(
        "5 log FaceCardReadings A/0.8/B=0.1,A=0.9 B/-/A=0.2,B=0.95"
    ));
    assert!(reported(
        "5 log FaceCardReadings A/0.8/A=0.9 B/-/A=0.2,B=0.95"
    ));
    assert!(reported("5 log FaceCardReadings A/0.8/A=0.9,B=0.1"));
    assert!(reported(
        "5 log FaceCardReadings A/0.8/A=0.9,C=0.1 B/-/A=0.2,B=0.95"
    ));
    assert!(reported(
        "6 log FaceCardReadings A/0.8/A=0.9,B=0.1 B/-/A=0.2,B=0.95"
    ));
    assert!(reported(
        "5 log FaceCardReadings A/0.8/A=0.9,B=0.1 C/-/A=0.2,B=0.95"
    ));
    assert!(reported("5 log CardsBelongToServant"));
}

#[test]
fn a_face_tie_keeps_each_sides_grouping_order() {
    let (tie, group, reading) = face_tie_inputs();
    let side = |lines: &[String], value: &str, support: &str| {
        let scored = with_scores(&lines[reading], "1.0", "1.0");
        let (head, _) = scored.rsplit_once(" support=").unwrap();
        with_line(
            &with_line(lines, reading, &format!("{head} support={support}")),
            group,
            &format!("= groupFaces {value}"),
        )
    };
    let case = |kotlin: &str, rust: &str, support_k: &str, support_r: &str| {
        compare_lines(
            &side(&tie.expected, kotlin, support_k),
            &side(&tie.actual, rust, support_r),
        )
    };
    for (kotlin, rust, support) in [
        ("A:AB B:CDE", "B:AB A:CDE", "-"),
        ("B:CDE A:AB", "B:AB A:CDE", "B"),
    ] {
        let comparison = case(kotlin, rust, support, support);
        assert!(
            comparison.failures.is_empty() && comparison.ties.len() == 1,
            "{kotlin} {rust} {comparison:?}"
        );
    }
    for (kotlin, rust, support_k, support_r) in [
        ("A:AB B:CDE", "A:CDE B:AB", "-", "-"),
        ("B:CDE A:AB", "A:AB B:CDE", "-", "-"),
        ("B:CDE A:AB", "A:CDE B:AB", "B", "B"),
        ("A:AB B:CDE", "B:AB A:CDE", "-", "B"),
        ("A:AB B:CDE", "B:AB A:CDE", "A", "A"),
    ] {
        assert!(
            !case(kotlin, rust, support_k, support_r).failures.is_empty(),
            "{kotlin} {rust} {support_k} {support_r} was excused"
        );
    }
}

fn segment_derive(step: &str, c: &Candidate) -> Option<String> {
    (step == "click close").then(|| format!("{},10", c.x))
}

fn two_frame_taps(kotlin_taps: [&str; 2], rust_taps: [&str; 2], once: bool) -> harness::Comparison {
    let lines = |taps: [&str; 2]| -> Vec<String> {
        vec![
            "0 screenshot f1".to_string(),
            format!("40000000 click {} x1", taps[0]),
            "160000000 screenshot f2".to_string(),
            format!("200000000 click {} x1", taps[1]),
            "= step ok".to_string(),
        ]
    };
    let kotlin: Candidates = vec![
        (
            "f1".to_string(),
            vec![candidate(20, 0.999_999), candidate(80, 0.999_998)],
        ),
        (
            "f2".to_string(),
            vec![candidate(30, 0.999_999), candidate(90, 0.999_998)],
        ),
    ];
    let rust: Candidates = vec![
        (
            "f1".to_string(),
            vec![candidate(80, 0.999_999), candidate(20, 0.999_998)],
        ),
        (
            "f2".to_string(),
            vec![candidate(90, 0.999_999), candidate(30, 0.999_998)],
        ),
    ];
    harness::compare_searches(
        &lines(kotlin_taps),
        &lines(rust_taps),
        &[harness::Search {
            kotlin: &kotlin,
            rust: &rust,
            derive: &segment_derive,
            clicks: &harness::CLOSE_CLICKS,
            once,
        }],
    )
}

#[test]
fn ties_of_a_repeated_search_are_judged_per_frame_and_of_a_cached_search_across_the_trace() {
    let each = two_frame_taps(["20,10", "30,10"], ["80,10", "90,10"], false);
    assert!(each.failures.is_empty() && each.ties.len() == 2, "{each:?}");
    let cached = two_frame_taps(["20,10", "30,10"], ["80,10", "90,10"], true);
    assert!(!cached.failures.is_empty(), "{cached:?}");
    let other_frame = two_frame_taps(["20,10", "80,10"], ["80,10", "90,10"], false);
    assert!(!other_frame.failures.is_empty(), "{other_frame:?}");
}

#[test]
fn a_cached_menu_tie_binds_every_later_step() {
    let expected = vec![
        "0 screenshot f".to_string(),
        locate(20),
        "40000000 screenshot g".to_string(),
        locate(30),
    ];
    let actual = vec![
        "0 screenshot f".to_string(),
        locate(80),
        "40000000 screenshot g".to_string(),
        locate(90),
    ];
    let kotlin: Candidates = vec![
        (
            "f".to_string(),
            vec![candidate(20, 0.999_999), candidate(80, 0.999_998)],
        ),
        (
            "g".to_string(),
            vec![candidate(30, 0.999_999), candidate(90, 0.999_998)],
        ),
    ];
    let rust: Candidates = vec![
        (
            "f".to_string(),
            vec![candidate(80, 0.999_999), candidate(20, 0.999_998)],
        ),
        (
            "g".to_string(),
            vec![candidate(90, 0.999_999), candidate(30, 0.999_998)],
        ),
    ];
    let comparison = harness::compare(&expected, &actual, &kotlin, &rust, &simple_derive);
    assert_eq!(comparison.ties.len(), 2, "{comparison:?}");
    assert!(!comparison.failures.is_empty(), "{comparison:?}");
}

const ATTACK_TAP: &str = " click 1150,600 x1";
const BACK_TAP: &str = " click 1200,685 x1";
const MASTER_C_TAP: &str = " click 1020,310 x1";

#[test]
fn hakuno_token_skips_plug_suit_shuffle_that_turn_but_normal_card_selection_still_runs() {
    check("battle_hakuno_shuffle_skips_plug_suit");
    let plug = inputs("battle_plug_suit_shuffle");
    assert!(plug.actual.iter().any(|l| l.ends_with(BACK_TAP)));
    assert!(plug.actual.iter().any(|l| l.ends_with(MASTER_C_TAP)));

    let hakuno = inputs("battle_hakuno_shuffle_skips_plug_suit");
    let after = hakuno
        .actual
        .iter()
        .position(|l| l.ends_with(" log ShuffleUntil"))
        .unwrap();
    let rest = &hakuno.actual[after..];
    assert_eq!(rest.iter().filter(|l| l.ends_with(ATTACK_TAP)).count(), 1);
    assert!(!rest.iter().any(|l| l.ends_with(BACK_TAP)));
    assert!(!rest.iter().any(|l| l.ends_with(MASTER_C_TAP)));
    assert!(rest.iter().any(|l| l.ends_with(" log ClickingCards")));
}

#[test]
fn basic_mode_keeps_skills_before_the_single_attack_screen_read() {
    check("battle_loop_three_waves");
    let run = inputs("battle_loop_three_waves");
    let lines = &run.actual;
    let attacks: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.ends_with(ATTACK_TAP))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(attacks.len(), 3);
    assert!(!lines.iter().any(|l| l.ends_with(BACK_TAP)));
    for attack in attacks {
        let decision = attack
            + lines[attack..]
                .iter()
                .position(|l| l.ends_with(" log CardDecision"))
                .unwrap();
        assert!(
            !lines[attack + 1..decision]
                .iter()
                .any(|l| l.contains(" click "))
        );
        assert!(
            lines[..attack]
                .iter()
                .rev()
                .take_while(|l| !l.ends_with(" log ClickingCards"))
                .any(|l| l.contains(" click "))
        );
    }
}

#[test]
fn face_card_readings_differ_when_the_support_differs() {
    let base = "5 log FaceCardReadings A/0.8/A=0.9,B=0.1 support=C".to_string();
    let other = "5 log FaceCardReadings A/0.8/A=0.9,B=0.1 support=-".to_string();
    assert!(
        !compare_lines(std::slice::from_ref(&base), &[other])
            .failures
            .is_empty()
    );
}
