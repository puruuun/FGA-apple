#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

use std::rc::Rc;

use automata::Clock;
use scripts::entrypoints::auto_battle::{AutoBattle, ExitReason};
use scripts::modules::connection_retry::ConnectionRetry;
use scripts::modules::support_class_picker::SupportClassPicker;
use scripts::modules::support_screen::{RealSupportScreen, SupportScreen};
use scripts::modules::support_screen_refresher::SupportScreenRefresher;
use scripts::modules::unsupported_settings::{SupportedConfig, SupportedRun};
use scripts::prefs::i_preferences::IPreferences;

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
    auto_battle_out_of_pods,
    auto_battle_inventory_full,
    auto_battle_wipe_after_repeat,
    auto_battle_wipe_then_support,
    auto_battle_death_animation,
    auto_battle_story_skip,
    auto_battle_jp_repeat_fallback,
);

fn stops_before_pod_tap(kotlin: &[String]) -> Vec<String> {
    let n = kotlin.len();
    let tap = kotlin
        .iter()
        .position(|l| l.ends_with(" click 840,564 x1"))
        .unwrap();
    assert!(kotlin[tap - 1].ends_with(" screenshot pods"));
    assert_eq!(kotlin[n - 4], "= autoBattle APRanOut");
    let mut rust = kotlin[..tap].to_vec();
    rust.push("= autoBattle PodUseConfirmation".to_string());
    rust.extend_from_slice(&kotlin[n - 3..]);
    rust
}

#[test]
fn auto_battle_pod_confirmation() {
    let (_, kotlin) = harness::scenario("auto_battle_pod_confirmation");
    check_against(
        "auto_battle_pod_confirmation",
        &stops_before_pod_tap(&kotlin),
    );
}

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
    let (upstream, _) = harness::scenario("auto_battle_copper_refill");
    let recipe = upstream.replace("pref ignore_teapot_storm_pod_usage true\n", "");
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
        "perServer copperApple \"-1\"",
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

fn build_with_refresher(
    foreign_config: bool,
    foreign_refresher_screen: bool,
    foreign_picker_screen: bool,
) -> (Option<ExitReason>, Vec<String>) {
    let (recipe, _) = harness::scenario("auto_battle_full_run");
    let host = harness::Host::new(&recipe);
    let clock: Rc<dyn Clock> = Rc::clone(&host) as Rc<dyn Clock>;
    let outcome = harness::with_harness(&host, |r| {
        let config = r.host.recipe.battle_config();
        let other = r.host.recipe.battle_config();
        let run = SupportedRun::check(&config, &r.host.prefs).unwrap();
        let supported = if foreign_config {
            SupportedConfig::check(&other, r.host.prefs.game_server()).unwrap()
        } else {
            run.supported()
        };
        let screen = RealSupportScreen::new(r.fgo, r.swipe);
        let other_screen = RealSupportScreen::new(r.fgo, r.swipe);
        let pick =
            |foreign: bool| -> &dyn SupportScreen { if foreign { &other_screen } else { &screen } };
        let refresher = SupportScreenRefresher::new(
            r.fgo,
            pick(foreign_refresher_screen),
            ConnectionRetry::new(),
            SupportClassPicker::new(pick(foreign_picker_screen), supported),
            Rc::clone(&clock),
        );
        match AutoBattle::new(r.fgo, run, &screen, &refresher, Rc::clone(&clock)) {
            Ok(_) => None,
            Err(error) => Some(error.exit_reason().cloned().unwrap()),
        }
    });
    (outcome, host.trace())
}

#[test]
fn a_refresher_not_built_from_the_run_is_refused_before_any_event() {
    for (config, refresher_screen, picker_screen) in [
        (true, false, false),
        (false, true, true),
        (false, true, false),
        (false, false, true),
    ] {
        let (outcome, trace) = build_with_refresher(config, refresher_screen, picker_screen);
        assert_eq!(outcome, Some(ExitReason::SupportNotFromRun));
        assert!(trace.is_empty(), "{trace:?}");
    }
    let (outcome, trace) = build_with_refresher(false, false, false);
    assert_eq!(outcome, None);
    assert_eq!(trace, vec!["0 log FaceCardCheck".to_string()]);
}
