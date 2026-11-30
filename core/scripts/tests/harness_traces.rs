#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

fn check(name: &str) {
    let (recipe, expected) = harness::scenario(name);
    assert_eq!(
        harness::frame_hashes(&recipe),
        harness::expected_hashes(name),
        "{name}: composed frames differ from Kotlin's"
    );
    let actual = harness::run(&recipe);
    let differences = harness::differences(&expected, &actual);
    for (e, a) in expected.iter().zip(&actual) {
        if e != a {
            println!("{name}: kotlin {e} | rust {a}");
        }
    }
    assert!(
        differences.is_empty(),
        "{name}: {} differences\n{}\nrust trace:\n{}",
        differences.len(),
        differences.join("\n"),
        actual.join("\n")
    );
}

#[test]
fn auto_choose_target() {
    check("auto_choose_target");
}

#[test]
fn auto_choose_target_repeat() {
    check("auto_choose_target_repeat");
}

#[test]
fn auto_choose_target_flat() {
    check("auto_choose_target_flat");
}

#[test]
fn card_swap_icon() {
    check("card_swap_icon");
}

#[test]
fn card_swap_icon_flat() {
    check("card_swap_icon_flat");
}

#[test]
fn battle_menu_found() {
    check("battle_menu_found");
}

#[test]
fn battle_menu_shifted() {
    check("battle_menu_shifted");
}

#[test]
fn battle_menu_partly_covered() {
    check("battle_menu_partly_covered");
}

#[test]
fn battle_menu_more_covered() {
    check("battle_menu_more_covered");
}

#[test]
fn partly_covered_targets() {
    check("partly_covered_targets");
}

#[test]
fn battle_menu_not_found() {
    check("battle_menu_not_found");
}

#[test]
fn battle_menu_near_flat() {
    check("battle_menu_near_flat");
}
