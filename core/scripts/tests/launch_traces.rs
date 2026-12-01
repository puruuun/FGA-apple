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
    party_select_equal_distance,
    launch_delay_capped,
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
);

#[test]
fn quest_item_use_is_refused_before_any_event_where_the_original_would_act() {
    let (upstream, _) = harness::scenario("launch_no_items");
    let recipe = upstream.replace("pref ignore_teapot_storm_pod_usage true\n", "");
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
        assert_eq!(harness::run(&ignored), harness::run(&upstream), "{line}");
    }
}
