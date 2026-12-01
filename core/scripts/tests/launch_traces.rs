#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

fn check_against(name: &str, expected: &[String]) {
    let (recipe, _) = harness::scenario(name);
    assert_eq!(
        harness::frame_hashes(&recipe),
        harness::expected_hashes(name),
        "{name}: frames"
    );
    let actual = harness::run(&recipe);
    let comparison = harness::compare_searches(expected, &actual, &[]);
    assert!(
        comparison.failures.is_empty(),
        "{name}: {:#?}\nrust:\n{}",
        comparison.failures,
        actual.join("\n")
    );
    assert!(comparison.ties.is_empty(), "{:?}", comparison.ties);
}

fn check(name: &str) {
    let (_, expected) = harness::scenario(name);
    check_against(name, &expected);
}

fn unknown_stops(kotlin: &[String]) -> Vec<String> {
    let n = kotlin.len();
    assert!(n >= 2);
    assert_eq!(kotlin[n - 2], "= items ok");
    assert_eq!(kotlin[n - 1], "= end");
    let mut rust = kotlin[..n - 2].to_vec();
    rust.push("= error QuestItemStateUnknown".to_string());
    rust
}

macro_rules! scenarios {
    ($($name:ident),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                check(stringify!($name));
            }
        )+
    };
}

scenarios!(
    party_select_other,
    party_select_same,
    party_select_not_found,
    party_select_not_found_other,
    party_select_nearest,
    party_select_last,
    party_select_out_of_range,
    party_unset,
    party_select_flat,
    launch_no_items,
    launch_ignore_items,
    launch_party_and_delay,
    launch_delay_clamped,
    items_read_states,
    items_direct_on_to_off,
    items_direct_off_probe_restore,
    items_direct_restore_fails,
    items_probe_no_response,
    items_dialog_both_on,
    items_dialog_open_off,
    items_dialog_close_ignored,
    items_dialog_toggle_ignored,
    items_unknown_then_readable,
    items_tuning,
    items_tuning_clamped,
    items_wait_multiplier,
    items_heading_threshold,
    items_states_apart,
    party_select_equal_distance,
    items_twin_close,
    items_similarity_minus5,
    items_similarity_default_low,
    launch_delay_capped,
    items_tap_settle_floor,
    withdraw_found,
    withdraw_disabled,
    withdraw_vanished,
    withdraw_moved,
    ce_drops_two,
    ce_drops_limit,
    ce_drops_limit_not_reached,
    ce_drops_limit_reached_later,
    ce_drops_after_exhausted,
    ce_drops_none,
    capture_mode,
    mission_popup_short,
    mission_popup_default,
    mission_popup_clamped,
    mission_popup_exact,
    withdraw_wait_multiplier,
    items_poll_interval_capped,
    items_subpixel_x,
);

macro_rules! unknown_scenarios {
    ($($name:ident),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let (_, kotlin) = harness::scenario(stringify!($name));
                check_against(stringify!($name), &unknown_stops(&kotlin));
            }
        )+
    };
}

unknown_scenarios!(
    items_unknown_both_icons,
    items_unknown_state_only,
    items_unknown_partial_dialog,
);

#[test]
fn quest_item_use_is_refused_before_any_event_where_the_original_would_act() {
    let (recipe, _) = harness::scenario("items_direct_on_to_off");
    for line in [
        "perServer quest_use_teapot true",
        "perServer quest_use_storm_pod true",
    ] {
        let text = recipe.replacen("server Kr\n", &format!("server Kr\n{line}\n"), 1);
        assert_eq!(
            harness::run(&text),
            vec!["= error UnsupportedSetting".to_string()],
            "{line}"
        );
        let ignored = text.replacen(
            "server Kr\n",
            "server Kr\npref ignore_teapot_storm_pod_usage true\n",
            1,
        );
        let trace = harness::run(&ignored);
        assert_eq!(trace.last().map(String::as_str), Some("= end"), "{line}");
        assert!(!trace.iter().any(|l| l.contains(" click ")), "{line}");
    }
}
