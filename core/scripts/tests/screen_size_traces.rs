#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/harness.rs"]
mod harness;

fn check(name: &str) {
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
    assert!(comparison.ties.is_empty(), "{:?}", comparison.ties);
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
    card_parser_affinity_outside_2622x1206,
    card_parser_affinity_outside_2400x1080,
    card_parser_affinity_edges_2622x1206,
    card_parser_affinity_edges_2400x1080,
    support_star_region_corner_2622x1206,
    support_star_region_corner_2400x1080,
    support_star_region_far_corner_2622x1206,
    support_star_region_far_corner_2400x1080,
    support_rows_2622x1206,
    support_rows_2400x1080,
    refill_copper_2622x1206,
    refill_copper_2400x1080,
    refill_limit_exact_2622x1206,
    refill_limit_exact_2400x1080,
    launch_party_and_delay_2622x1206,
    launch_party_and_delay_2400x1080,
    withdraw_found_2622x1206,
    withdraw_found_2400x1080,
    auto_battle_full_run_2622x1206,
    auto_battle_full_run_2400x1080,
);

#[test]
fn frames_have_the_image_size_of_their_screen() {
    assert_eq!(harness::frame_size((1280, 720)), (1280, 720));
    assert_eq!(harness::frame_size((2622, 1206)), (1565, 720));
    assert_eq!(harness::frame_size((2400, 1080)), (1600, 720));
    let (recipe, _) = harness::scenario("withdraw_found_2622x1206");
    assert!(recipe.contains("noise 0 0 1565 720 "));
}

#[test]
fn rust_bounds_candidates_are_kotlins_positions_with_close_scores() {
    let mut compared = 0;
    for name in ["support_rows_2622x1206", "support_rows_2400x1080"] {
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
