use std::path::Path;
use std::rc::Rc;

use scripts::entrypoints::auto_battle::ExitReason;
use scripts::prefs::i_preferences::IPreferences;
use serde::Deserialize;

use crate::Options;
use crate::config::{FileConfig, Settings, open_config, parse_config};
use crate::live::{Live, Transport};
use crate::port::Screen;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Host {
    frame_url: String,
    serial_port: Option<String>,
    screen_width: i32,
    screen_height: i32,
    avoid_lo: Option<i32>,
    avoid_hi: Option<i32>,
}

#[derive(Clone, Copy)]
enum Mode {
    Dry,
    Live,
}

impl Mode {
    fn parse(options: &mut Options<'_>) -> Result<Self, String> {
        let dry = options.flag("--dry-run");
        let live = options.flag("--live");
        match (dry, live) {
            (true, false) => Ok(Self::Dry),
            (false, true) => Ok(Self::Live),
            _ => Err("choose exactly one of --dry-run and --live".into()),
        }
    }
}

pub fn battle(
    input: &Path,
    mut options: Options<'_>,
    connect: impl FnOnce(&str, Option<&str>) -> Result<Box<dyn Transport>, String>,
) -> Result<String, String> {
    let mode = Mode::parse(&mut options)?;
    let host = options
        .value("--host")?
        .ok_or("--host=FILE is required for battle")?;
    let export = options.value("--fga")?.map(Path::new);
    let assets = crate::assets_dir(&mut options)?;
    let data = Path::new(options.value("--data")?.unwrap_or("data"));
    options.finish()?;
    let settings = FileConfig::load(input, export)?.decode()?;
    let file = open_config(Path::new(host))?;
    // Hold the lock on the handle we actually read until the driver shuts down.
    if matches!(mode, Mode::Live) {
        file.try_lock()
            .map_err(|_| "host profile is in use or cannot be locked")?;
    }
    start(&settings, parse_config(&file)?, mode, assets, data, connect)
}

fn start(
    settings: &Settings,
    host: Host,
    mode: Mode,
    assets: &Path,
    data: &Path,
    connect: impl FnOnce(&str, Option<&str>) -> Result<Box<dyn Transport>, String>,
) -> Result<String, String> {
    let run = settings.checked_for_session()?;
    let per = settings.prefs.selected_server_config_pref();
    let screen = Screen::checked(host.screen_width, host.screen_height)?;

    let stop = data.join("stop");
    if !data.is_dir() || crate::live::stop_requested(&stop)? {
        return Err("expected a data directory without a stop marker".into());
    }
    if !assets.join("En/battle_menu.png").is_file() {
        return Err("missing En templates under --assets".into());
    }
    let (port, avoid) = match mode {
        Mode::Dry => (None, None),
        Mode::Live => {
            if !per.should_limit_runs || per.limit_runs <= 0 {
                return Err("live input requires a positive run limit".into());
            }
            let port = host
                .serial_port
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .ok_or("live input requires serialPort")?;
            let band = host
                .avoid_lo
                .zip(host.avoid_hi)
                .filter(|&(lo, hi)| 0 <= lo && lo < hi && hi <= 32767)
                .ok_or("live input requires calibrated avoidLo and avoidHi")?;
            (Some(port), Some(band))
        }
    };
    eprintln!(
        "{} {}",
        if avoid.is_some() { "live" } else { "dry-run" },
        settings.summary(&run)
    );
    let device = connect(&host.frame_url, port)?;
    let live = Rc::new(Live::new(device, screen, avoid, settings.timing, stop)?);
    let exit = crate::engine::run(live.clone(), &settings.prefs, run, screen, assets, data)?;
    if let Some(error) = live.failure() {
        return Err(error);
    }
    let reason = crate::exit_name(&exit.reason);
    let runs = settings.prefs.completed_runs().unwrap_or(0);
    let report = format!(
        "exit={reason} runs={runs} refills={}",
        exit.state.times_refilled
    );
    match exit.reason {
        ExitReason::LimitRuns(_) | ExitReason::StopAfterThisRun => Ok(report),
        _ => Err(report),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::Cell;
    use std::fs;
    use std::time::Duration;

    fn settings(json: serde_json::Value) -> Settings {
        serde_json::from_value::<FileConfig>(json)
            .unwrap()
            .decode()
            .unwrap()
    }

    fn host() -> Host {
        serde_json::from_value(json!({
            "screenWidth":1280,"screenHeight":720,
            "frameUrl":"http://frames.invalid","serialPort":"COM9999",
            "avoidLo":120,"avoidHi":150
        }))
        .unwrap()
    }

    fn start_with_fake(
        settings: &Settings,
        host: Host,
        mode: Mode,
        data: &Path,
        opened: &Cell<usize>,
    ) -> Result<String, String> {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fga/app/src/main/assets");
        start(settings, host, mode, &assets, data, |_, port| {
            opened.set(opened.get() + 1);
            assert_eq!(port.is_some(), matches!(mode, Mode::Live));
            Err("test boundary".into())
        })
    }

    #[test]
    fn invalid_ce_limit_never_constructs_transport() {
        let opened = Cell::new(0);
        for mode in [Mode::Dry, Mode::Live] {
            for limit in [i32::MIN, -1, 0] {
                let config = serde_json::from_value::<FileConfig>(json!({"perServer":{
                    "should_limit_runs":true,"limit_runs":"1",
                    "should_limit_ces":true,"limit_ces":limit.to_string()
                }}))
                .unwrap();
                let result = config.decode().and_then(|settings| {
                    start_with_fake(&settings, host(), mode, Path::new("."), &opened)
                });
                assert_eq!(opened.get(), 0);
                assert_eq!(result.unwrap_err(), "limit_ces must be positive");
            }
        }
    }

    #[test]
    fn explicit_modes_and_flags_are_required() {
        for flags in [
            vec![],
            vec!["--live", "--dry-run"],
            vec!["--live", "--allow-refill"],
            vec!["--live", "--allow-refill=0"],
            vec!["--live", "--allow-refill=3"],
            vec!["--dry-run", "--allow-refill=3"],
            vec!["--live", "--live"],
        ] {
            let mut args = Options(flags);
            assert!(Mode::parse(&mut args).and_then(|_| args.finish()).is_err());
        }
    }

    #[test]
    fn unapproved_resource_or_unbounded_runs_never_construct_transport() {
        let opened = Cell::new(0);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let unrestricted = settings(json!({}));
        let copper = settings(
            json!({"perServer":{"should_limit_runs":true,"limit_runs":"2",
            "refill_resource_x":["Copper"],"copperApple":"3"}}),
        );
        assert!(start_with_fake(&unrestricted, host(), Mode::Live, root, &opened).is_err());
        let empty = settings(
            json!({"perServer":{"should_limit_runs":true,"limit_runs":"2",
             "refill_resource_x":["Copper"],"copperApple":"0"}}),
        );
        let mixed = settings(
            json!({"perServer":{"should_limit_runs":true,"limit_runs":"2",
             "refill_resource_x":["Copper","Gold"],"copperApple":"3"}}),
        );
        let wait = settings(
            json!({"perServer":{"should_limit_runs":true,"limit_runs":"1",
             "wait_for_ap_regeneration":true}}),
        );
        for input in [&copper, &empty, &mixed, &wait] {
            for mode in [Mode::Live, Mode::Dry] {
                assert!(start_with_fake(input, host(), mode, root, &opened).is_err());
            }
        }
        assert_eq!(opened.get(), 0);
    }

    #[test]
    fn master_menu_actions_are_offline_only_even_when_a_shuffle_calls_them() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let opened = Cell::new(0);
        for battle in [
            json!({"autoskill_cmd":"j1k"}),
            json!({"autoskill_cmd":"a1,#,b,l"}),
            json!({"autoskill_cmd":"a,x11"}),
            json!({"shuffle_cards":"NoEffective"}),
            json!({"shuffle_cards":"NoNPMatching"}),
        ] {
            let config = settings(json!({
                "perServer":{"should_limit_runs":true,"limit_runs":"1"},
                "battleConfig":battle
            }));
            config.checked().unwrap();
            for mode in [Mode::Live, Mode::Dry] {
                let error = start_with_fake(&config, host(), mode, root, &opened).unwrap_err();
                assert_eq!(opened.get(), 0, "{battle}");
                assert!(error.contains("master skill"), "{error}");
            }
        }
    }

    #[test]
    fn servant_skills_and_inactive_shuffle_do_not_need_the_master_menu() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let opened = Cell::new(0);
        for shuffle in ["None", "FirstTurnStartCondition"] {
            let config = settings(json!({
                "perServer":{"should_limit_runs":true,"limit_runs":"1"},
                "battleConfig":{"autoskill_cmd":"a1,b2", "shuffle_cards":shuffle}
            }));
            for mode in [Mode::Live, Mode::Dry] {
                let error = start_with_fake(&config, host(), mode, root, &opened).unwrap_err();
                assert_eq!(error, "test boundary");
            }
        }
        assert_eq!(opened.get(), 4);
    }

    #[test]
    fn no_connection_without_calibration_and_no_port_in_dry_run() {
        let opened = Cell::new(0);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let config = settings(json!({"perServer":{"should_limit_runs":true,"limit_runs":"1"}}));
        let mut missing = host();
        missing.avoid_hi = None;
        assert!(start_with_fake(&config, missing, Mode::Live, root, &opened).is_err());
        assert_eq!(opened.get(), 0);
        assert_eq!(
            start_with_fake(&config, host(), Mode::Dry, root, &opened).unwrap_err(),
            "test boundary"
        );
        assert_eq!(opened.get(), 1);
    }

    #[test]
    fn preexisting_stop_is_preserved_and_blocks_start() {
        let opened = Cell::new(0);
        let root = std::env::temp_dir().join("codex/pc-runner");
        fs::create_dir_all(&root).unwrap();
        let dir = root.join(format!("stop-before-launch-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let stop = dir.join("stop");
        fs::write(&stop, b"stop").unwrap();
        let config = settings(json!({"perServer":{"should_limit_runs":true,"limit_runs":"1"}}));
        assert!(start_with_fake(&config, host(), Mode::Live, &dir, &opened).is_err());
        assert_eq!(opened.get(), 0);
        assert_eq!(fs::read(&stop).unwrap(), b"stop");
        fs::remove_file(stop).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn only_waits_get_the_kotlin_wait_multiplier() {
        let entry = settings(json!({"global":{"wait_multiplier":150}}));
        let t = entry.timing;
        assert_eq!(
            (
                t.click_hold_ms,
                t.click_wait_ms,
                t.swipe_ms,
                t.swipe_wait_ms
            ),
            (50, 450, 300, 1050)
        );
    }

    #[test]
    fn concurrent_live_session_is_rejected_and_released_on_failure() {
        let data = std::env::temp_dir()
            .join("codex/pc-runner")
            .join(format!("session-lock-{}", std::process::id()));
        fs::create_dir_all(&data).unwrap();
        let profile = data.join("settings.json");
        fs::write(
            &profile,
            r#"{"perServer":{"should_limit_runs":true,"limit_runs":"1"}}"#,
        )
        .unwrap();
        let local_host = data.join("host.json");
        let contents = r#"{"frameUrl":"http://frames.invalid","serialPort":"COM9999","screenWidth":1280,"screenHeight":720,"avoidLo":120,"avoidHi":150}"#;
        fs::write(&local_host, contents).unwrap();
        let host_arg = format!("--host={}", local_host.display());
        let data_arg = format!("--data={}", data.display());
        let assets_arg = format!(
            "--assets={}/../../fga/app/src/main/assets",
            env!("CARGO_MANIFEST_DIR")
        );
        let options = || Options(vec!["--live", &host_arg, &data_arg, &assets_arg]);
        let opens = Cell::new(0);
        for _ in 0..2 {
            let result = battle(&profile, options(), |_, _| {
                opens.set(opens.get() + 1);
                let again = battle(&profile, options(), |_, _| {
                    opens.set(opens.get() + 1);
                    Err("second open".into())
                });
                assert_eq!(
                    again.unwrap_err(),
                    "host profile is in use or cannot be locked"
                );
                Err("test boundary".into())
            });
            assert_eq!(result.unwrap_err(), "test boundary");
        }
        let preserved = fs::read_to_string(&local_host).unwrap();
        fs::remove_file(&local_host).unwrap();
        fs::remove_file(&profile).unwrap();
        fs::remove_dir(&data).unwrap();
        assert_eq!(preserved, contents);
        assert_eq!(opens.get(), 2);
    }

    #[test]
    fn invalid_battle_cannot_start_the_transport() {
        let cfg = settings(json!({
            "perServer":{"should_limit_runs":true,"limit_runs":"1"},
            "battleConfig":{"autoskill_cmd":"!unpublished!"}
        }));
        let opened = Cell::new(0);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let result = start_with_fake(&cfg, host(), Mode::Live, root, &opened);
        assert_eq!(opened.get(), 0);
        assert_eq!(result.unwrap_err(), "invalid skill command");
    }

    struct Fake {
        frames: std::collections::VecDeque<(Vec<u8>, u64)>,
        sent: Rc<std::cell::RefCell<Vec<String>>>,
    }

    impl Transport for Fake {
        fn frame(&mut self) -> Result<(Vec<u8>, u64), String> {
            self.sent.borrow_mut().push("frame".into());
            self.frames.pop_front().ok_or("no more frames".into())
        }

        fn command(&mut self, line: &str, _: Duration) -> Result<String, String> {
            self.sent.borrow_mut().push(line.into());
            match line {
                "STAT" => Ok("OK connected=1 encrypted=1 hidsub=1 down=0".into()),
                "AVOID 120 150" => Ok("OK".into()),
                _ => Err("private".into()),
            }
        }
    }

    // First frame of auto_battle_turn_wait_1280x720.recipe and its Kotlin trace.
    fn menu() -> Vec<u8> {
        marked_frame(
            include_bytes!("../../testdata/synthetic/harness/En/menu.png"),
            1082,
            630,
        )
    }
    fn marked_frame(png: &[u8], x: i64, y: i64) -> Vec<u8> {
        use image::{ExtendedColorType, GrayImage, Luma, codecs::jpeg::JpegEncoder, imageops};
        let template = image::load_from_memory(png).unwrap().to_luma8();
        let mut background = GrayImage::from_pixel(1280, 720, Luma([100]));
        imageops::replace(&mut background, &template, x, y);
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 100)
            .encode(background.as_raw(), 1280, 720, ExtendedColorType::L8)
            .unwrap();
        jpeg
    }

    #[test]
    fn live_script_sends_one_mapped_tap_and_stops_on_lost_ack_while_dry_run_sends_none() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let assets = root.join("../../fga/app/src/main/assets");
        for mode in [Mode::Live, Mode::Dry] {
            let cfg = settings(json!({
                "perServer":{"should_limit_runs":true,"limit_runs":"1"},
                "global":{"wait_multiplier":1,"click_wait_time":0,"ignore_teapot_storm_pod_usage":true},
                "battleConfig":{"support_mode":"First"}
            }));
            let sent = Rc::new(std::cell::RefCell::new(Vec::new()));
            let result = start(&cfg, host(), mode, &assets, root, |_, port| {
                assert_eq!(port.is_some(), matches!(mode, Mode::Live));
                Ok(Box::new(Fake {
                    frames: [(menu(), 0)].into(),
                    sent: sent.clone(),
                }))
            });
            match mode {
                Mode::Live => {
                    assert_eq!(result.unwrap_err(), "board communication failed");
                    let expected = format!("TAP {} {} 50", 1145 * 32767 / 1280, 220 * 32767 / 720);
                    assert_eq!(
                        *sent.borrow(),
                        ["STAT", "AVOID 120 150", "frame", &expected]
                    );
                }
                Mode::Dry => {
                    assert_eq!(result.unwrap_err(), "frame capture failed");
                    assert_eq!(*sent.borrow(), ["frame", "frame"]);
                }
            }
        }
    }

    #[test]
    fn expired_menu_action_requires_a_new_matching_screen() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let assets = root.join("../../fga/app/src/main/assets");
        let mut black = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut black)
            .encode(
                &vec![0; 1280 * 720],
                1280,
                720,
                image::ExtendedColorType::L8,
            )
            .unwrap();
        for (next, allowed) in [(black, false), (menu(), true)] {
            let cfg = settings(json!({
                "perServer":{"should_limit_runs":true,"limit_runs":"1"},
                "battleConfig":{"support_mode":"First"}
            }));
            let sent = Rc::new(std::cell::RefCell::new(Vec::new()));
            let result = start(&cfg, host(), Mode::Live, &assets, root, |_, _| {
                Ok(Box::new(Fake {
                    frames: [(menu(), 2000), (next, 0)].into(),
                    sent: sent.clone(),
                }))
            });
            let mut expected = vec!["STAT", "AVOID 120 150", "frame", "frame"];
            if allowed {
                expected.push("TAP 29311 10012 50");
            }
            assert_eq!(*sent.borrow(), expected);
            let error = result.unwrap_err();
            if allowed {
                assert_eq!(error, "board communication failed");
            } else {
                assert_eq!(error, "expired input no longer matches the screen");
            }
        }
    }

    fn check_burst_transition(
        cfg: &Settings,
        before: Vec<u8>,
        after: Vec<u8>,
        delay: Duration,
        stale_age_ms: Option<u64>,
        expected: [(i32, i32); 2],
    ) {
        struct Transition {
            delay: Duration,
            before: Vec<u8>,
            after: Vec<u8>,
            stale_age_ms: Option<u64>,
            remaining: usize,
            taps: Rc<std::cell::RefCell<Vec<String>>>,
        }
        impl Transport for Transition {
            fn frame(&mut self) -> Result<(Vec<u8>, u64), String> {
                self.remaining = self
                    .remaining
                    .checked_sub(1)
                    .ok_or("unexpected extra screenshot")?;
                if self.taps.borrow().is_empty() {
                    Ok((self.before.clone(), 0))
                } else if let Some(age) = self.stale_age_ms.take() {
                    Ok((self.before.clone(), age))
                } else {
                    Ok((self.after.clone(), 0))
                }
            }
            fn command(&mut self, line: &str, _: Duration) -> Result<String, String> {
                match line {
                    "STAT" => Ok("OK connected=1 encrypted=1 hidsub=1 down=0".into()),
                    "AVOID 120 150" => Ok("OK".into()),
                    _ => {
                        self.taps.borrow_mut().push(line.into());
                        if self.taps.borrow().len() == 1 {
                            std::thread::sleep(self.delay);
                            Ok("OK".into())
                        } else {
                            Err("end of script".into())
                        }
                    }
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let assets = root.join("../../fga/app/src/main/assets");
        let taps = Rc::new(std::cell::RefCell::new(Vec::new()));
        let result = start(cfg, host(), Mode::Live, &assets, root, |_, _| {
            Ok(Box::new(Transition {
                delay,
                stale_age_ms,
                remaining: 10,
                before,
                after,
                taps: taps.clone(),
            }))
        });
        let expected =
            expected.map(|(x, y)| format!("TAP {} {} 50", x * 32767 / 1280, y * 32767 / 720));
        assert_eq!(*taps.borrow(), expected);
        assert_eq!(result.unwrap_err(), "board communication failed");
    }

    fn check_result_transition(delay: Duration, stale_age_ms: Option<u64>) {
        let cfg = settings(
            json!({"perServer":{"should_limit_runs":true,"limit_runs":"1"},
            "global":{"wait_multiplier":1,"ignore_teapot_storm_pod_usage":true}}),
        );
        check_burst_transition(
            &cfg,
            marked_frame(
                include_bytes!("../../testdata/synthetic/harness/Kr/result.png"),
                208,
                182,
            ),
            marked_frame(
                include_bytes!("../../testdata/synthetic/harness/Kr/mat_rewards.png"),
                1053,
                626,
            ),
            delay,
            stale_age_ms,
            [(800, 675), (1110, 643)],
        );
    }

    #[test]
    fn result_burst_stops_on_transition_and_returns_to_detection() {
        for delay in [Duration::from_millis(210), Duration::from_millis(2050)] {
            check_result_transition(delay, None);
        }
    }

    #[test]
    fn stale_result_after_ack_does_not_repeat_tap() {
        check_result_transition(Duration::from_millis(210), Some(400));
    }

    #[test]
    fn mission_burst_stops_when_the_repeat_button_disappears() {
        let cfg = settings(json!({
            "perServer":{"should_limit_runs":true,"limit_runs":"2"},
            "global":{"mission_popup_clear":true,"mission_popup_clear_seconds":1,
                      "ignore_teapot_storm_pod_usage":true}
        }));
        check_burst_transition(
            &cfg,
            marked_frame(
                include_bytes!("../../testdata/synthetic/harness/Kr/repeat.png"),
                825,
                556,
            ),
            menu(),
            Duration::from_millis(210),
            None,
            [(640, 50), (1145, 220)],
        );
    }

    #[test]
    fn a_blank_white_startup_frame_never_sends_a_better_fgo_skip_tap() {
        use image::{GrayImage, Luma, codecs::jpeg::JpegEncoder};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let assets = root.join("../../fga/app/src/main/assets");
        let mut white = Vec::new();
        JpegEncoder::new_with_quality(&mut white, 100)
            .encode_image(&GrayImage::from_pixel(1280, 720, Luma([255])))
            .unwrap();
        for server in ["En BFGO", "Jp BFGO"] {
            let cfg = settings(json!({
                "server":server,
                "perServer":{"should_limit_runs":true,"limit_runs":"1"},
                "global":{"wait_multiplier":1, "ignore_teapot_storm_pod_usage":true}
            }));
            let sent = Rc::new(std::cell::RefCell::new(Vec::new()));
            let result = start(&cfg, host(), Mode::Live, &assets, root, |_, _| {
                Ok(Box::new(Fake {
                    frames: [(white.clone(), 0), (white.clone(), 0)].into(),
                    sent: sent.clone(),
                }))
            });
            assert_eq!(
                *sent.borrow(),
                ["STAT", "AVOID 120 150", "frame", "frame", "frame"],
                "{server}"
            );
            assert_eq!(result.unwrap_err(), "frame capture failed");
        }
    }

    #[test]
    fn better_fgo_np_burst_stops_when_the_battle_menu_disappears() {
        use image::{ExtendedColorType, GrayImage, Luma, codecs::jpeg::JpegEncoder, imageops};
        let cfg = settings(json!({
            "server":"En BFGO",
            "perServer":{"should_limit_runs":true,"limit_runs":"1"},
            "global":{"wait_multiplier":1,"ignore_teapot_storm_pod_usage":true}
        }));
        let marker = image::load_from_memory(include_bytes!(
            "../../testdata/synthetic/harness/En/battle_menu.png"
        ))
        .unwrap()
        .to_luma8();
        let mut image = GrayImage::from_pixel(1280, 720, Luma([80]));
        imageops::replace(
            &mut image,
            &GrayImage::from_pixel(410, 210, Luma([230])),
            435,
            245,
        );
        imageops::replace(&mut image, &marker, 1160, 189);
        let mut before = Vec::new();
        JpegEncoder::new_with_quality(&mut before, 100)
            .encode(image.as_raw(), 1280, 720, ExtendedColorType::L8)
            .unwrap();
        check_burst_transition(
            &cfg,
            before,
            menu(),
            Duration::from_millis(210),
            None,
            [(640, 275), (1145, 220)],
        );
    }
}
