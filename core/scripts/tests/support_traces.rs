#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

fn check(name: &str) -> harness::Comparison {
    let (recipe, expected) = harness::scenario(name);
    assert_eq!(
        harness::frame_hashes(&recipe),
        harness::expected_hashes(name),
        "{name}: frames"
    );
    let actual = harness::run(&recipe);
    let comparison = harness::compare_searches(&expected, &actual, &[]);
    assert!(
        comparison.failures.is_empty(),
        "{name}: {:#?}\nrust:\n{}",
        comparison.failures,
        actual.join("\n")
    );
    comparison
}

macro_rules! scenarios {
    ($($name:ident),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let comparison = check(stringify!($name));
                assert!(comparison.ties.is_empty(), "{:?}", comparison.ties);
            }
        )+
    };
}

scenarios!(
    support_is_in_support,
    support_list_states,
    support_first_done,
    support_first_refresh,
    support_not_found_cooldown,
    support_not_found_manual,
    support_not_found_refresh_button,
    support_not_found_late_refresh,
    support_not_found_late_refresh_short,
    support_wait_error_cooldown,
    support_class_tab,
    support_class_mix,
    support_retry_dialog,
    support_dialog_wait,
    support_dialog_wait_multiplier,
    support_first_vanish_threshold,
    support_manual,
    support_scroll,
    support_scroll_multiplier,
    support_rows,
    support_rows_flat,
    support_rows_near_flat,
    support_rows_order,
    support_grand_tuning,
    support_bounds_threshold,
    support_first_vanish_below,
    support_first_vanish_above,
    support_skill_threshold,
    support_preferred_first_page,
    support_preferred_after_scroll,
    support_preferred_after_refresh,
    support_scroll_end,
    support_ce_mlb,
    support_ce_blank,
    support_ce_grand,
    support_ce_grand_bond_np,
    support_ce_grand_bond_default,
    support_friends_only,
    support_grand_servant,
    support_max_ascended_skills,
    support_fallback_first,
    support_fallback_manual,
    support_fallback_all_fail,
    support_manual_then_preferred,
    support_preferred_not_set,
    support_portrait_flat,
    support_is_in_support_threshold,
    support_guest_outside_friend_region,
    support_friends_only_any_friend,
    support_preferred_two_matches,
    support_grand_servant_label_edges,
    support_ce_grand_label_edges,
    support_servant_friend_lock,
    support_grand16_kr,
    support_grand16_kr_not_set,
    support_friend_names_second,
    support_star_region_corner,
    support_servant_friend_lock_crops,
    support_blank_ce_threshold,
    support_grand16_kr_blank_rows,
    support_grand16_kr_no_servant,
    support_star_region_far_corner,
);

#[test]
fn rust_bounds_candidates_are_kotlins_positions_with_close_scores() {
    let mut compared = 0;
    for name in [
        "support_rows",
        "support_rows_flat",
        "support_rows_near_flat",
        "support_rows_order",
        "support_bounds_threshold",
        "support_portrait_flat",
    ] {
        let (recipe, _) = harness::scenario(name);
        let kotlin =
            harness::parse_candidates(&harness::read_file(name, "bounds_candidates").unwrap());
        let rust = harness::bounds_candidates(&recipe);
        assert_eq!(kotlin.len(), rust.len(), "{name}");
        for ((kf, kl), (rf, rl)) in kotlin.iter().zip(&rust) {
            assert_eq!(kf, rf, "{name}");
            assert_eq!(kl.len(), rl.len(), "{name} {kf}: {kl:?} {rl:?}");
            for k in kl {
                let same: Vec<_> = rl.iter().filter(|r| (r.x, r.y) == (k.x, k.y)).collect();
                assert_eq!(same.len(), 1, "{name} {kf}: {kl:?} {rl:?}");
                assert!(
                    (k.score - same[0].score).abs() <= harness::TIE_BAND,
                    "{name} {kf}: {kl:?} {rl:?}"
                );
                compared += 1;
            }
        }
    }
    assert!(compared > 0);
}

#[test]
fn a_refused_configuration_reaches_no_screenshot_tap_or_log_through_support() {
    let (recipe, _) = harness::scenario("support_preferred_first_page");
    for refused in [
        "config support_score_62_check true",
        "config support_np_level_check true",
        "config support_pref_np_list [\"Excalibur\"]",
        "config support_append_skill_check true\nconfig support_append_skill_max_1 true",
    ] {
        let text = recipe.replacen("server Kr\n", &format!("server Kr\n{refused}\n"), 1);
        assert_ne!(text, recipe);
        assert_eq!(
            harness::run(&text),
            vec!["= error UnsupportedSetting".to_string()],
            "{refused}"
        );
    }
}

#[test]
fn a_scenario_that_never_ends_fails_through_the_virtual_time_cap() {
    let (recipe, _) = harness::scenario("support_dialog_wait");
    let endless: String = recipe
        .lines()
        .filter(|line| !line.starts_with("show "))
        .map(|line| format!("{line}\n"))
        .collect();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let outcome = std::panic::catch_unwind(|| harness::run(&endless));
        let message = match outcome {
            Ok(trace) => format!("ended with {} lines", trace.len()),
            Err(payload) => payload
                .downcast_ref::<String>()
                .cloned()
                .unwrap_or_default(),
        };
        sender.send(message).unwrap();
    });
    let message = receiver
        .recv_timeout(std::time::Duration::from_secs(300))
        .expect("the endless scenario neither ended nor hit the cap within 300 s");
    assert!(message.starts_with("virtual time passed"), "{message}");
}
