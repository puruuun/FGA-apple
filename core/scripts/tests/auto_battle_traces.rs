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
    auto_battle_full_run,
    auto_battle_limit_runs,
    auto_battle_copper_refill,
    auto_battle_copper_exhausted,
    auto_battle_stop_after_this_run,
    auto_battle_withdraw_then_limit,
    auto_battle_screenshot_fails_after_refill,
    auto_battle_default_config,
    auto_battle_ap_ran_out,
    auto_battle_wipe_default,
);

fn counted_before_confirm(kotlin: &[String]) -> Vec<String> {
    let n = kotlin.len();
    assert!(n >= 3);
    let state = &kotlin[n - 3];
    let persist = &kotlin[n - 2];
    assert!(state.contains(" refills=0 refillLimit=3 "), "{state}");
    assert!(persist.contains(" copper=3 "), "{persist}");
    let mut rust = kotlin.to_vec();
    rust[n - 3] = state.replace(" refills=0 ", " refills=1 ");
    rust[n - 2] = persist.replace(" copper=3 ", " copper=2 ");
    rust
}

macro_rules! counted_before_confirm_scenarios {
    ($($name:ident),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let (_, kotlin) = harness::scenario(stringify!($name));
                check_against(stringify!($name), &counted_before_confirm(&kotlin));
            }
        )+
    };
}

counted_before_confirm_scenarios!(
    auto_battle_refill_exit_at_confirm,
    auto_battle_refill_tap_fails_at_confirm,
);

#[test]
fn refused_run_settings_end_before_any_event() {
    let (recipe, _) = harness::scenario("auto_battle_copper_refill");
    for line in [
        "perServer refill_resource_x [\"Gold\"]",
        "perServer refill_resource_x [\"Copper\",\"Gold\"]",
        "perServer selected_apple \"Gold\"",
        "pref screenshot_drops true",
        "pref screenshot_bond true",
        "pref selected_boost_item \"1\"",
        "perServer should_limit_mats true",
        "config battle_config_mat [\"Proof\"]",
        "perServer quest_use_teapot true",
        "config bond_result_track true",
    ] {
        let key: Vec<&str> = line.split(' ').take(2).collect();
        let mut text: String = recipe
            .lines()
            .filter(|l| l.split(' ').take(2).collect::<Vec<_>>() != key)
            .map(|l| format!("{l}\n"))
            .collect();
        text.push_str(&format!("{line}\n"));
        assert_eq!(
            harness::run(&text),
            vec!["= error UnsupportedSetting".to_string()],
            "{line}"
        );
    }
}
