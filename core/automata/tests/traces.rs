#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use automata::{
    AutomataApi, AutomataError, DurationExt, Location, LocationExt, PatternMapExt, Region,
    RegionExt,
};
use common::{Config, FakePattern, check, matches, optional, pattern, run};

const ZERO: Duration = Duration::ZERO;

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn secs(value: u64) -> Duration {
    Duration::from_secs(value)
}

fn a() -> FakePattern {
    FakePattern::template("A", 50, 40)
}

fn b() -> FakePattern {
    FakePattern::template("B", 30, 30)
}

fn big() -> FakePattern {
    FakePattern::template("Big", 300, 300)
}

fn r() -> Region {
    Region::new(500, 300, 400, 200).unwrap()
}

fn r2() -> Region {
    Region::new(1000, 800, 300, 300).unwrap()
}

fn empty() -> FakePattern {
    FakePattern::frame(128, &[])
}

fn with_a() -> FakePattern {
    FakePattern::frame(128, &[(&a(), 300, 200, 0.9)])
}

fn frames(list: Vec<FakePattern>) -> Config {
    Config {
        frames: list,
        ..Config::default()
    }
}

#[test]
fn exists_found_at_once() {
    let trace = run(frames(vec![with_a()]), |c| {
        c.out("exists", r().exists(c.api, &a(), ZERO, None)?)
    });
    check("exists_found_at_once", trace);
}

#[test]
fn exists_found_after_frames() {
    let trace = run(frames(vec![empty(), empty(), empty(), with_a()]), |c| {
        c.out("exists", r().exists(c.api, &a(), secs(3), None)?)
    });
    check("exists_found_after_frames", trace);
}

#[test]
fn exists_times_out() {
    let trace = run(frames(vec![empty()]), |c| {
        c.out("exists", r().exists(c.api, &a(), secs(1), None)?)
    });
    check("exists_times_out", trace);
}

#[test]
fn exists_zero_timeout_absent() {
    let trace = run(frames(vec![empty()]), |c| {
        c.out("exists", r().exists(c.api, &a(), ZERO, None)?)
    });
    check("exists_zero_timeout_absent", trace);
}

#[test]
fn wait_vanish_vanishes() {
    let trace = run(frames(vec![with_a(), with_a(), empty()]), |c| {
        c.out("vanished", r().wait_vanish(c.api, &a(), secs(5), None)?)
    });
    check("wait_vanish_vanishes", trace);
}

#[test]
fn wait_vanish_times_out() {
    let trace = run(frames(vec![with_a()]), |c| {
        c.out("vanished", r().wait_vanish(c.api, &a(), ms(700), None)?)
    });
    check("wait_vanish_times_out", trace);
}

#[test]
fn wait_vanish_at_once() {
    let trace = run(frames(vec![empty()]), |c| {
        c.out("vanished", r().wait_vanish(c.api, &a(), secs(2), None)?)
    });
    check("wait_vanish_at_once", trace);
}

#[test]
fn exit_mid_wait() {
    let config = Config {
        exit_at_ms: Some(500),
        ..frames(vec![empty()])
    };
    let trace = run(config, |c| {
        c.out("exists", r().exists(c.api, &a(), secs(5), None)?)
    });
    check("exit_mid_wait", trace);
}

#[test]
fn exit_before_start() {
    let config = Config {
        exit_at_ms: Some(0),
        ..frames(vec![with_a()])
    };
    let trace = run(config, |c| {
        c.out("exists", r().exists(c.api, &a(), secs(1), None)?)
    });
    check("exit_before_start", trace);
}

#[test]
fn exit_during_screenshot_with_matches() {
    let frame = FakePattern::frame(128, &[(&a(), 300, 200, 0.9), (&a(), 360, 200, 0.85)]);
    let config = Config {
        exit_at_ms: Some(20),
        ..frames(vec![frame])
    };
    let trace = run(config, |c| {
        c.out("findAll", matches(&r().find_all(c.api, &a(), None)?))
    });
    check("exit_during_screenshot_with_matches", trace);
}

#[test]
fn exit_during_screenshot_without_matches() {
    let config = Config {
        exit_at_ms: Some(20),
        ..frames(vec![empty()])
    };
    let trace = run(config, |c| {
        c.out("findAll", matches(&r().find_all(c.api, &a(), None)?))
    });
    check("exit_during_screenshot_without_matches", trace);
}

#[test]
fn similarity_override() {
    let frame = FakePattern::frame(128, &[(&a(), 300, 200, 0.85)]);
    let trace = run(frames(vec![frame]), |c| {
        c.out("default", matches(&r().find_all(c.api, &a(), None)?))?;
        c.out("0.9", matches(&r().find_all(c.api, &a(), Some(0.9))?))?;
        c.out("0.85", matches(&r().find_all(c.api, &a(), Some(0.85))?))?;
        c.out("exists 0.86", r().exists(c.api, &a(), ZERO, Some(0.86))?)
    });
    check("similarity_override", trace);
}

#[test]
fn min_similarity_pref() {
    let config = Config {
        min_similarity: 0.9,
        ..frames(vec![FakePattern::frame(128, &[(&a(), 300, 200, 0.85)])])
    };
    let trace = run(config, |c| {
        c.out("default", matches(&r().find_all(c.api, &a(), None)?))?;
        c.out("0.8", matches(&r().find_all(c.api, &a(), Some(0.8))?))
    });
    check("min_similarity_pref", trace);
}

#[test]
fn region_clipped_right_bottom() {
    let frame = FakePattern::frame(128, &[(&a(), 1210, 660, 0.9), (&a(), 1250, 690, 0.95)]);
    let clipped = Region::new(2400, 1300, 400, 300).unwrap();
    let trace = run(frames(vec![frame]), |c| {
        c.out("findAll", matches(&clipped.find_all(c.api, &a(), None)?))?;
        c.out("getPattern", pattern(&clipped.get_pattern(c.api, "edge")?))
    });
    check("region_clipped_right_bottom", trace);
}

#[test]
fn region_clipped_left() {
    let frame = FakePattern::frame(128, &[(&a(), 20, 60, 0.9)]);
    let clipped = Region::new(-100, 100, 400, 200).unwrap();
    let trace = run(frames(vec![frame]), |c| {
        c.out("findAll", matches(&clipped.find_all(c.api, &a(), None)?))
    });
    check("region_clipped_left", trace);
}

#[test]
fn template_larger_than_region() {
    let frame = FakePattern::frame(128, &[(&big(), 100, 100, 0.99)]);
    let trace = run(frames(vec![frame]), |c| {
        c.out("findAll", matches(&r().find_all(c.api, &big(), None)?))
    });
    check("template_larger_than_region", trace);
}

#[test]
fn find_all_order_and_collections() {
    let frame = FakePattern::frame(
        128,
        &[
            (&a(), 260, 160, 0.85),
            (&a(), 330, 160, 0.95),
            (&a(), 300, 205, 0.9),
            (&b(), 380, 160, 0.99),
        ],
    );
    let trace = run(frames(vec![frame]), |c| {
        c.out("findAll", matches(&r().find_all(c.api, &a(), None)?))?;
        c.out("find", optional(r().find(c.api, &a(), None)?))?;
        c.out("find 0.995", optional(r().find(c.api, &b(), Some(0.995))?))?;
        c.out(
            "findCollection",
            optional(r().find_collection(c.api, &[&big(), &b(), &a()], None)?),
        )?;
        c.out("contains", r().contains(c.api, &b())?)?;
        c.out(
            "containsCollection",
            r().contains_collection(c.api, &[&big(), &b()])?,
        )?;
        c.out(
            "containsCollection none",
            r().contains_collection(c.api, &[&big()])?,
        )
    });
    check("find_all_order_and_collections", trace);
}

#[test]
fn exists_map_any() {
    let frame = FakePattern::frame(128, &[(&b(), 520, 410, 0.9)]);
    let trace = run(frames(vec![frame]), |c| {
        let (a, b) = (a(), b());
        let items = [(&a, r()), (&b, r2())];
        c.out("any", items.exists(c.api, ZERO, None, false)?)?;
        c.out("all", items.exists(c.api, ZERO, None, true)?)
    });
    check("exists_map_any", trace);
}

#[test]
fn exists_map_all_after_frames() {
    let both = FakePattern::frame(128, &[(&a(), 300, 200, 0.9), (&b(), 520, 410, 0.9)]);
    let trace = run(frames(vec![with_a(), with_a(), both]), |c| {
        let (a, b) = (a(), b());
        let items = [(&a, r()), (&b, r2())];
        c.out("all", items.exists(c.api, secs(2), None, true)?)
    });
    check("exists_map_all_after_frames", trace);
}

#[test]
fn exists_map_inside_same_snap() {
    let trace = run(frames(vec![empty(), with_a()]), |c| {
        let a = a();
        let items = [(&a, r())];
        let inside = c
            .api
            .use_same_snap_in(|| items.exists(c.api, secs(1), None, false))?;
        c.out("inside", inside)?;
        c.out("after", items.exists(c.api, ZERO, None, false)?)
    });
    check("exists_map_inside_same_snap", trace);
}

#[test]
fn same_snap_shares_one_screenshot() {
    let frame = FakePattern::frame(128, &[(&a(), 300, 200, 0.9), (&b(), 520, 410, 0.9)]);
    let trace = run(frames(vec![frame, empty()]), |c| {
        c.api.use_same_snap_in(|| {
            c.out("a", r().contains(c.api, &a())?)?;
            c.out("b", r2().contains(c.api, &b())?)?;
            c.api
                .use_same_snap_in(|| c.out("inner a", r().contains(c.api, &a())?))?;
            c.out("b after inner", r2().contains(c.api, &b())?)
        })?;
        c.out("outside", r().contains(c.api, &a())?)
    });
    check("same_snap_shares_one_screenshot", trace);
}

#[test]
fn use_color() {
    let trace = run(frames(vec![with_a()]), |c| {
        c.api.use_color(|| {
            c.out("color", r().contains(c.api, &a())?)?;
            c.api
                .use_color(|| c.out("nested", r().contains(c.api, &a())?))?;
            c.out("after nested", r().contains(c.api, &a())?)
        })?;
        c.out("outside", r().contains(c.api, &a())?)
    });
    check("use_color", trace);
}

#[test]
fn is_white_and_black() {
    let config = frames(vec![
        FakePattern::frame(230, &[]),
        FakePattern::frame(30, &[]),
        FakePattern::frame(128, &[]),
    ]);
    let trace = run(config, |c| {
        c.out("white", r().is_white(c.api)?)?;
        c.out("black", r().is_black(c.api)?)?;
        c.out("white", r().is_white(c.api)?)?;
        c.out("black", r().is_black(c.api)?)
    });
    check("is_white_and_black", trace);
}

#[test]
fn get_pattern() {
    let trace = run(frames(vec![with_a()]), |c| {
        c.out("pattern", pattern(&r().get_pattern(c.api, "cut")?))?;
        c.out("untagged", pattern(&r2().get_pattern(c.api, "")?))
    });
    check("get_pattern", trace);
}

#[test]
fn detect_text() {
    let config = Config {
        ocr_text: "123".to_owned(),
        ..frames(vec![with_a()])
    };
    let trace = run(config, |c| {
        c.out("plain", r().detect_text(c.api, false)?)?;
        c.out("outlined", r().detect_text(c.api, true)?)
    });
    check("detect_text", trace);
}

#[test]
fn clicks() {
    let trace = run(Config::default(), |c| {
        Location::new(1000, 500).click(c.api, 1)?;
        r().click(c.api, 2)?;
        Location::new(-10, 3000).click(c.api, 1)?;
        c.out("clicked", "ok")
    });
    check("clicks", trace);
}

#[test]
fn click_exit() {
    let config = Config {
        exit_at_ms: Some(50),
        ..Config::default()
    };
    let trace = run(config, |c| {
        Location::new(1000, 500).click(c.api, 1)?;
        c.out("first", "ok")?;
        Location::new(1000, 500).click(c.api, 1)?;
        c.out("second", "ok")
    });
    check("click_exit", trace);
}

#[test]
fn waits() {
    let config = Config {
        wait_multiplier: 1.5,
        ..Config::default()
    };
    let trace = run(config, |c| {
        secs(2).wait(c.api, true)?;
        secs(2).wait(c.api, false)?;
        ZERO.wait(c.api, true)?;
        Duration::from_nanos(1_500_001).wait(c.api, false)?;
        ms(1).wait(c.api, true)?;
        Duration::from_nanos(1).wait(c.api, true)?;
        Duration::from_nanos(333_333_333).wait(c.api, true)?;
        c.out("waited", "ok")
    });
    check("waits", trace);
}

#[test]
fn wait_exit() {
    let config = Config {
        exit_at_ms: Some(1000),
        ..Config::default()
    };
    let trace = run(config, |c| {
        ms(600).wait(c.api, true)?;
        c.out("first", "ok")?;
        ms(600).wait(c.api, true)?;
        c.out("second", "ok")
    });
    check("wait_exit", trace);
}

#[test]
fn swipes() {
    let trace = run(Config::default(), |c| {
        c.swiper
            .invoke(Location::new(100, 200), Location::new(900, 1200))?;
        c.swiper
            .scroll(Location::new(100, 200), Location::new(900, 1200))?;
        c.out("swiped", "ok")
    });
    check("swipes", trace);
}

#[test]
fn swipe_multiplier() {
    let config = Config {
        swipe_multiplier: 0.5,
        ..Config::default()
    };
    let trace = run(config, |c| {
        c.swiper
            .invoke(Location::new(100, 200), Location::new(900, 1201))?;
        c.swiper
            .invoke(Location::new(100, 100), Location::new(-500, 300))?;
        c.swiper
            .scroll(Location::new(100, 100), Location::new(-500, 300))?;
        c.out("swiped", "ok")
    });
    check("swipe_multiplier", trace);
}

#[test]
fn slow_screenshot() {
    let config = Config {
        screenshot_cost_ms: 400,
        ..frames(vec![empty()])
    };
    let trace = run(config, |c| {
        c.out("exists", r().exists(c.api, &a(), secs(1), None)?)
    });
    check("slow_screenshot", trace);
}

#[test]
fn scan_wait_multiplier() {
    let config = Config {
        wait_multiplier: 2.0,
        ..frames(vec![empty()])
    };
    let trace = run(config, |c| {
        c.out("exists", r().exists(c.api, &a(), secs(1), None)?)
    });
    check("scan_wait_multiplier", trace);
}

#[test]
fn scan_wait_fraction_multiplier() {
    let config = Config {
        wait_multiplier: 1.3,
        screenshot_cost_ms: 37,
        ..frames(vec![empty()])
    };
    let trace = run(config, |c| {
        c.out("exists", r().exists(c.api, &a(), secs(1), None)?)
    });
    check("scan_wait_fraction_multiplier", trace);
}

#[test]
fn pause_resume() {
    let config = Config {
        pause_ms: Some((100, 2000)),
        ..frames(vec![empty(), empty(), with_a()])
    };
    let trace = run(config, |c| {
        c.out("exists", r().exists(c.api, &a(), secs(3), None)?)?;
        Location::new(1000, 500).click(c.api, 1)?;
        c.out("clicked", "ok")
    });
    check("pause_resume", trace);
}

#[test]
fn pause_then_exit() {
    let config = Config {
        pause_ms: Some((100, 5000)),
        exit_at_ms: Some(1500),
        ..frames(vec![empty()])
    };
    let trace = run(config, |c| {
        c.out("exists", r().exists(c.api, &a(), secs(3), None)?)
    });
    check("pause_then_exit", trace);
}

#[test]
fn debug_off() {
    let config = Config {
        debug_mode: false,
        ..frames(vec![with_a()])
    };
    let trace = run(config, |c| {
        c.out("exists", r().exists(c.api, &a(), ZERO, None)?)?;
        c.out("pattern", pattern(&r().get_pattern(c.api, "cut")?))?;
        r().click(c.api, 1)?;
        c.out("clicked", "ok")
    });
    check("debug_off", trace);
}

#[test]
fn matcher_direct() {
    let trace = run(frames(vec![empty(), with_a()]), |c| {
        c.out("exists", c.matcher.exists(r(), &a(), secs(1), None)?)?;
        c.out("vanish", c.matcher.wait_vanish(r(), &a(), ZERO, None)?)
    });
    check("matcher_direct", trace);
}

#[test]
fn wait_exit_already_requested() {
    let config = Config {
        exit_at_ms: Some(50),
        ..Config::default()
    };
    let trace = run(config, |c| {
        Location::new(1000, 500).click(c.api, 1)?;
        c.out("clicked", "ok")?;
        secs(1).wait(c.api, true)?;
        c.out("waited", "ok")
    });
    check("wait_exit_already_requested", trace);
}

#[test]
fn wait_pause_already_requested() {
    let config = Config {
        pause_ms: Some((50, 2000)),
        ..Config::default()
    };
    let trace = run(config, |c| {
        Location::new(1000, 500).click(c.api, 1)?;
        c.out("clicked", "ok")?;
        secs(1).wait(c.api, true)?;
        c.out("waited", "ok")
    });
    check("wait_pause_already_requested", trace);
}

#[test]
fn wait_vanish_exit_before_start() {
    let config = Config {
        exit_at_ms: Some(0),
        ..frames(vec![with_a()])
    };
    let trace = run(config, |c| {
        c.out("vanished", r().wait_vanish(c.api, &a(), secs(1), None)?)
    });
    check("wait_vanish_exit_before_start", trace);
}

#[test]
fn pause_spurious_wake() {
    let config = Config {
        pause_ms: Some((100, 2000)),
        spurious_wakes: 1,
        ..Config::default()
    };
    let trace = run(config, |c| {
        Location::new(1000, 500).click(c.api, 1)?;
        Location::new(1000, 500).click(c.api, 1)?;
        c.out("clicked", "ok")
    });
    check("pause_spurious_wake", trace);
}

#[test]
fn screenshot_fails_in_same_snap() {
    let config = Config {
        failing_screenshot: Some(1),
        ..frames(vec![with_a(), with_a(), with_a()])
    };
    let trace = run(config, |c| {
        c.out("before", r().contains(c.api, &a())?)?;
        match c
            .api
            .use_same_snap_in(|| c.out("inside", r().contains(c.api, &a())?))
        {
            Err(AutomataError::Platform(_)) => c.out("snap", "error")?,
            other => other?,
        }
        c.out("after", r().contains(c.api, &a())?)
    });
    check("screenshot_fails_in_same_snap", trace);
}

#[test]
fn screenshot_fails_in_exists_map() {
    let config = Config {
        failing_screenshot: Some(0),
        ..frames(vec![with_a(), with_a()])
    };
    let trace = run(config, |c| {
        let a = a();
        let items = [(&a, r())];
        match items.exists(c.api, secs(1), None, false) {
            Ok(found) => c.out("map", found)?,
            Err(AutomataError::Platform(_)) => c.out("map", "error")?,
            Err(e) => return Err(e),
        }
        c.out("after", r().contains(c.api, &a)?)
    });
    check("screenshot_fails_in_exists_map", trace);
}

#[test]
fn game_area_reads() {
    let config = Config {
        record_game_area: true,
        ..frames(vec![with_a(), empty()])
    };
    let trace = run(config, |c| {
        c.out("contains", r().contains(c.api, &a())?)?;
        c.out("pattern", pattern(&r().get_pattern(c.api, "cut")?))?;
        c.out("white", r().is_white(c.api)?)?;
        Location::new(1000, 500).click(c.api, 1)?;
        r().click(c.api, 1)?;
        c.out("exists", r().exists(c.api, &a(), secs(1), None)?)?;
        let a = a();
        let items = [(&a, r())];
        c.out("map", items.exists(c.api, ZERO, None, false)?)?;
        c.api
            .use_same_snap_in(|| c.out("snap", r().contains(c.api, &a)?))?;
        c.swiper
            .invoke(Location::new(100, 200), Location::new(900, 1200))?;
        c.out("done", "ok")
    });
    check("game_area_reads", trace);
}
