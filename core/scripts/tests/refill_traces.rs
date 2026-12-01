#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

use automata::Location;
use scripts::enums::refill_resource_enum::RefillResourceEnum;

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
    refill_copper,
    refill_copper_continue,
    refill_limit_exact,
    refill_limit_wait_regen,
    refill_off_ap_ran_out,
    refill_off_wait_regen,
    refill_zero_copper,
    refill_no_stamina,
    refill_wait_multiplier,
    refill_stamina_flat,
    refill_stamina_threshold,
);

const SCENARIOS: [&str; 11] = [
    "refill_copper",
    "refill_copper_continue",
    "refill_limit_exact",
    "refill_limit_wait_regen",
    "refill_off_ap_ran_out",
    "refill_off_wait_regen",
    "refill_zero_copper",
    "refill_no_stamina",
    "refill_wait_multiplier",
    "refill_stamina_flat",
    "refill_stamina_threshold",
];

fn screen_taps() -> (Vec<String>, Vec<String>, String, String) {
    let (recipe, _) = harness::scenario("refill_copper");
    let host = harness::Host::new(&recipe);
    harness::with_harness(&host, |r| {
        let text = |l: Location| {
            let screen = r.transform.to_screen_location(l).unwrap();
            format!("{},{}", screen.x, screen.y)
        };
        let copper = r
            .fgo
            .locations
            .locate_refill_resource(RefillResourceEnum::Copper)
            .into_iter()
            .map(text)
            .collect();
        let others = RefillResourceEnum::ENTRIES
            .iter()
            .filter(|resource| **resource != RefillResourceEnum::Copper)
            .flat_map(|resource| r.fgo.locations.locate_refill_resource(*resource))
            .map(text)
            .collect();
        (
            copper,
            others,
            text(r.fgo.locations.stamina_ok_click),
            text(r.fgo.locations.stamina_close_click),
        )
    })
}

fn taps(trace: &[String]) -> Vec<String> {
    trace
        .iter()
        .filter_map(|line| {
            let mut words = line.split(' ');
            words.next()?;
            (words.next()? == "click").then(|| words.next().map(str::to_string))?
        })
        .collect()
}

#[test]
fn a_copper_refill_taps_the_scrollbar_the_copper_apple_and_the_confirm_button_only() {
    let (copper, _, ok, _) = screen_taps();
    let (recipe, _) = harness::scenario("refill_copper");
    let trace = harness::run(&recipe);
    let mut expected = copper.clone();
    expected.push(ok);
    assert_eq!(taps(&trace), expected);
    assert_eq!(copper.len(), 2);
}

#[test]
fn no_refill_scenario_taps_where_another_resource_is() {
    let (copper, others, ok, close) = screen_taps();
    assert!(!others.is_empty());
    let mut tapped = 0;
    for name in SCENARIOS {
        let (recipe, _) = harness::scenario(name);
        for tap in taps(&harness::run(&recipe)) {
            assert!(
                copper.contains(&tap) || tap == ok || tap == close,
                "{name}: {tap}"
            );
            if others.contains(&tap) {
                assert!(copper.contains(&tap), "{name}: {tap}");
            }
            tapped += 1;
        }
    }
    assert!(tapped > 0);
}

#[test]
fn every_refused_refill_combination_reaches_no_screenshot_tap_or_log() {
    let (recipe, _) = harness::scenario("refill_copper");
    let without: String = recipe
        .lines()
        .filter(|line| {
            !line.starts_with("perServer refill_resource_x")
                && !line.starts_with("perServer selected_apple")
        })
        .map(|line| format!("{line}\n"))
        .collect();
    let mut refused = 0;
    for resources in [
        r#"["Gold"]"#,
        r#"["Copper","Gold"]"#,
        r#"["Gold","Copper"]"#,
        r#"["Copper","Copper"]"#,
        r#"["SQ"]"#,
        r#"["Bronze"]"#,
        r#"["Silver"]"#,
        r#"["Copper","Bronze","Silver","Gold","SQ"]"#,
    ] {
        for selected in ["Copper", "Gold", "SQ"] {
            let text = without.replacen(
                "server Kr\n",
                &format!(
                    "server Kr\nperServer refill_resource_x {resources}\nperServer selected_apple \"{selected}\"\n"
                ),
                1,
            );
            assert_eq!(
                harness::run(&text),
                vec!["= error UnsupportedSetting".to_string()],
                "{resources} {selected}"
            );
            refused += 1;
        }
    }
    for selected in ["Bronze", "Silver", "Gold", "SQ"] {
        let text = without.replacen(
            "server Kr\n",
            &format!(
                "server Kr\nperServer refill_resource_x [\"Copper\"]\nperServer selected_apple \"{selected}\"\n"
            ),
            1,
        );
        assert_eq!(
            harness::run(&text),
            vec!["= error UnsupportedSetting".to_string()],
            "Copper with {selected} selected"
        );
        refused += 1;
    }
    assert_eq!(refused, 28);
}

#[test]
fn every_refused_run_setting_reaches_no_screenshot_tap_or_log() {
    let (recipe, _) = harness::scenario("refill_copper");
    for line in [
        "pref screenshot_drops true",
        "pref screenshot_bond true",
        "pref selected_boost_item \"0\"",
        "pref selected_boost_item \"1\"",
        "pref selected_boost_item \"3\"",
        "config bond_result_track true",
        "config bond_result_stop_on_max true",
        "config battle_config_mat [\"Proof\"]",
        "perServer should_limit_mats true",
    ] {
        let text = recipe.replacen("server Kr\n", &format!("server Kr\n{line}\n"), 1);
        assert_eq!(
            harness::run(&text),
            vec!["= error UnsupportedSetting".to_string()],
            "{line}"
        );
    }
}

#[test]
fn the_cap_is_the_checked_copper_count_whatever_the_preferences_say_later() {
    use scripts::entrypoints::auto_battle::ExitReason;
    use scripts::enums::game_server_enum::GameServer;
    use scripts::modules::refill::Refill;
    use scripts::modules::unsupported_settings::SupportedRun;
    use scripts::prefs::per_server_config_prefs::PerServerConfigPrefs;
    use scripts::prefs::pref_maker::PrefStore;
    use scripts::prefs::preferences::{Preferences, PrefsCore};
    use scripts::script_error::ScriptError;

    let (recipe, _) = harness::scenario("refill_copper");
    let running: String = recipe
        .lines()
        .filter(|line| !line.starts_with("perServer"))
        .map(|line| format!("{line}\n"))
        .collect::<String>()
        .replacen(
            "server Kr\n",
            "server Kr\nperServer refill_resource_x [\"Copper\"]\nperServer selected_apple \"Gold\"\nperServer goldApple \"5\"\nperServer copperApple \"9\"\n",
            1,
        );
    let checked = Preferences::new(
        PrefsCore::from_store(&PrefStore::new()),
        GameServer::Kr,
        PerServerConfigPrefs {
            resources: vec![RefillResourceEnum::Copper],
            selected_apple: RefillResourceEnum::Copper,
            copper_apple: 2,
            gold_apple: 5,
            ..PerServerConfigPrefs::default()
        },
    );
    let host = harness::Host::new(&running);
    let config = host.recipe.battle_config();
    let plan = SupportedRun::check(&config, &checked)
        .unwrap()
        .into_parts()
        .refill;
    let outcomes = harness::with_harness(&host, |r| {
        let mut refill = Refill::new(plan);
        let outcomes: Vec<Result<(), ScriptError>> = (0..4).map(|_| refill.refill(r.fgo)).collect();
        (
            outcomes,
            refill.times_refilled(),
            refill.copper_count_after(),
        )
    });
    assert_eq!(outcomes.1, 2);
    assert_eq!(outcomes.2, Some(0));
    assert!(outcomes.0[0].is_ok() && outcomes.0[1].is_ok());
    for later in &outcomes.0[2..] {
        assert_eq!(later, &Err(ScriptError::BattleExit(ExitReason::APRanOut)));
    }
    let (copper, _, ok, _) = screen_taps();
    let mut expected = Vec::new();
    for _ in 0..2 {
        expected.extend(copper.clone());
        expected.push(ok.clone());
    }
    assert_eq!(taps(&host.trace()), expected);
}
