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
);

#[test]
fn rust_bounds_candidates_are_kotlins_positions_with_close_scores() {
    let mut compared = 0;
    for name in [
        "support_rows",
        "support_rows_flat",
        "support_rows_near_flat",
        "support_rows_order",
    ] {
        let (recipe, _) = harness::scenario(name);
        let kotlin =
            harness::parse_candidates(&harness::read_file(name, "bounds_candidates").unwrap());
        let rust = harness::bounds_candidates(&recipe);
        assert_eq!(kotlin.len(), rust.len(), "{name}");
        for ((kf, kl), (rf, rl)) in kotlin.iter().zip(&rust) {
            assert_eq!(kf, rf, "{name}");
            assert_eq!(kl.len(), rl.len(), "{name} {kf}: {kl:?} {rl:?}");
            for (k, r) in kl.iter().zip(rl) {
                assert_eq!((k.x, k.y), (r.x, r.y), "{name} {kf}: {kl:?} {rl:?}");
                assert!(
                    (k.score - r.score).abs() <= harness::SCORE_TOLERANCE,
                    "{name} {kf}: {kl:?} {rl:?}"
                );
                compared += 1;
            }
        }
    }
    assert!(compared > 0);
}
