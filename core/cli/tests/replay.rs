#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;
#[path = "../../scripts/tests/common/harness.rs"]
mod harness;

use common::{Fixture, text};
use image::{ExtendedColorType, GrayImage, codecs::jpeg::JpegEncoder, imageops};
use serde_json::{Value, json};
use std::fs;
use std::process::Output;

// Render only the input frames. The expected actions come from the pinned
// Kotlin traces, never from running the Rust script.
fn sample(width: u32, height: u32) -> Fixture {
    render(
        width,
        height,
        &format!("auto_battle_turn_wait_{width}x{height}"),
        json!({
            "server":"Kr",
            "global":{"wait_before_turn":700, "wait_multiplier":150, "ignore_teapot_storm_pod_usage":true},
            "perServer":{"should_limit_runs":true,"limit_runs":"1"}
        }),
    )
}

fn render(width: u32, height: u32, scenario: &str, config: Value) -> Fixture {
    let case = Fixture::new();
    let (recipe, trace) = harness::scenario(scenario);
    let host = harness::Host::new(&recipe);
    let metadata = json!({
        "formatVersion":1, "screenWidth":width, "screenHeight":height,
        "gameServer":"Kr", "battleConfig":{"support_mode":"First", "name":"unpublished"},
        "fgaCommit":null
    });
    case.write("meta.json", metadata.to_string());
    case.write("run.json", config.to_string());
    fs::create_dir(case.0.join("frames")).unwrap();
    let mut last = "";
    let mut events = Vec::new();
    let mut t = 0;
    let mut exit = None;
    let mut completed = None;
    for row in &trace {
        let words: Vec<_> = row.split_whitespace().collect();
        if words[0] == "=" {
            match words[1] {
                "autoBattle" => exit = Some(words[2]),
                "persist" => {
                    completed = Some(
                        words
                            .last()
                            .unwrap()
                            .strip_prefix("completed=")
                            .unwrap()
                            .parse::<i32>()
                            .unwrap(),
                    )
                }
                _ => {}
            }
            continue;
        }
        t = words[0].parse::<u64>().unwrap() / 1_000_000;
        let event = match words[1] {
            "screenshot" => {
                let name = words[2];
                if name != last {
                    let source = host.compose(name).unwrap();
                    let plane = source.pattern().image();
                    let gray = GrayImage::from_raw(
                        plane.width() as u32,
                        plane.height() as u32,
                        plane.pixels().to_vec(),
                    )
                    .unwrap();
                    let frame =
                        imageops::resize(&gray, width, height, imageops::FilterType::Nearest);
                    let mut jpeg = Vec::new();
                    JpegEncoder::new_with_quality(&mut jpeg, 100)
                        .encode(frame.as_raw(), width, height, ExtendedColorType::L8)
                        .unwrap();
                    case.write(&format!("frames/{t:08}.jpg"), jpeg);
                    last = name;
                }
                json!({"t":t,"type":"screenshot"})
            }
            "click" => {
                let (x, y) = words[2].split_once(',').unwrap();
                json!({"t":t,"type":"tap","x":x.parse::<i32>().unwrap(),"y":y.parse::<i32>().unwrap(),
                    "times":words[3].strip_prefix('x').unwrap().parse::<i32>().unwrap()})
            }
            "notify" => json!({"t":t,"type":"notify","text":"unpublished"}),
            "log" => json!({"t":t,"type":"log","text":"unpublished"}),
            "sleep" => continue,
            action => panic!("unhandled trace action {action}"),
        };
        events.push(event.to_string());
    }
    events.push(
        json!({"t":t+40,"type":"exit","reason":exit.unwrap(),"runs":completed.unwrap()})
            .to_string(),
    );
    case.write("events.jsonl", events.join("\n") + "\n");
    case
}

fn replay(case: &Fixture) -> Output {
    let assets = harness::core_dir().join("../fga/app/src/main/assets");
    case.run(
        "replay",
        &case.0,
        &[
            "--config=run.json",
            &format!("--assets={}", assets.display()),
        ],
    )
}

fn full_run(width: u32, height: u32) {
    let case = sample(width, height);
    let output = case.run("inspect", &case.0, &[]);
    let summary = text(&output);
    assert!(output.status.success(), "{summary}");
    assert!(
        summary.contains("frames=11") && summary.contains("complete=true"),
        "{summary}"
    );
    assert!(!summary.contains("unpublished"));
    let actual = replay(&case);
    let report = text(&actual);
    assert!(actual.status.success(), "{width}x{height}: {report}");
    assert!(
        report.contains("matched=12") && report.contains("LimitRuns") && report.contains("runs=1"),
        "{report}"
    );
    assert!(!report.contains("unpublished"));
}

#[test]
fn kotlin_run_at_1280x720() {
    full_run(1280, 720);
}

#[test]
fn kotlin_run_at_2622x1206() {
    full_run(2622, 1206);
}

#[test]
fn kotlin_run_at_2400x1080() {
    full_run(2400, 1080);
}

fn read_events(case: &Fixture) -> Vec<Value> {
    fs::read_to_string(case.0.join("events.jsonl"))
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect()
}

fn write_events(case: &Fixture, lines: &[Value]) {
    case.write(
        "events.jsonl",
        lines
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n",
    );
}

#[test]
fn exit_before_previous_calls_cannot_pass() {
    let case = sample(1280, 720);
    let mut lines = read_events(&case);
    lines.last_mut().unwrap()["t"] = json!(0);
    write_events(&case, &lines);
    let result = replay(&case);
    assert!(!result.status.success());
    assert!(text(&result).contains("exit precedes"), "{}", text(&result));
}

#[test]
fn skipped_capture_must_reference_a_valid_jpeg() {
    let case = sample(1280, 720);
    let mut lines = read_events(&case);
    let t = lines.last().unwrap()["t"].as_u64().unwrap() - 1;
    lines.insert(lines.len() - 1, json!({"t":t,"type":"screenshot"}));
    write_events(&case, &lines);
    let frame = format!("frames/{t:08}.jpg");
    case.write(&frame, b"unpublished invalid JPEG");
    let result = replay(&case);
    let report = text(&result);
    assert!(!result.status.success());
    assert!(
        report.contains("JPEG")
            && report.contains(&format!("frame={t}ms"))
            && !report.contains("unpublished"),
        "{report}"
    );
    case.write(
        &frame,
        fs::read(case.0.join("frames/00000000.jpg")).unwrap(),
    );
    let result = replay(&case);
    assert!(result.status.success(), "{}", text(&result));
}

#[test]
fn first_mismatching_tap_stops_before_the_next_frame() {
    let case = sample(1280, 720);
    let mut lines = read_events(&case);
    let first = lines.iter().position(|e| e["type"] == "tap").unwrap();
    lines[first]["x"] = json!(1144);
    case.write("frames/00003910.jpg", b"unpublished malformed JPEG");
    write_events(&case, &lines);
    assert_first_difference(&case, first);

    lines.insert(
        first + 1,
        json!({
            "t":1, "type":"pinch", "performed":true, "durationMs":100,
            "ax1":1, "ay1":2, "ax2":3, "ay2":4,
            "bx1":5, "by1":6, "bx2":7, "by2":8
        }),
    );
    write_events(&case, &lines);
    assert_first_difference(&case, first);
}

#[test]
fn missing_later_frame_cannot_mask_first_tap_difference() {
    let case = sample(1280, 720);
    let mut lines = read_events(&case);
    let first = lines.iter().position(|e| e["type"] == "tap").unwrap();
    lines[first]["x"] = json!(1144);
    for event in &mut lines {
        event["t"] = json!(event["t"].as_u64().unwrap() + 1);
    }
    fs::rename(
        case.0.join("frames/00000000.jpg"),
        case.0.join("frames/00000001.jpg"),
    )
    .unwrap();
    lines.insert(first + 1, json!({"t":0,"type":"screenshot"}));
    write_events(&case, &lines);
    assert_first_difference(&case, first);
}

fn assert_first_difference(case: &Fixture, first: usize) {
    let result = replay(case);
    let report = text(&result);
    assert!(!result.status.success());
    assert!(
        report.contains(&format!("line {}", first + 1))
            && report.contains("1144")
            && report.contains("1145")
            && report.contains("last message=CaptureMode"),
        "{report}"
    );
    assert!(!report.contains("unpublished"));
}

#[test]
fn an_incomplete_recording_can_be_inspected_but_cannot_pass() {
    let case = Fixture::new();
    case.write("meta.json", r#"{"formatVersion":1,"screenWidth":1280,"screenHeight":720,"gameServer":"Kr","battleConfig":{},"fgaCommit":null}"#);
    case.write("events.jsonl", "{\"t\":10,\"type\":\"screenshot\"}\n");
    case.write("run.json", "{}");
    fs::create_dir(case.0.join("frames")).unwrap();
    case.write("frames/00000000.jpg", b"not used");
    let inspected = case.run("inspect", &case.0, &[]);
    assert!(inspected.status.success() && text(&inspected).contains("complete=false"));
    let result = replay(&case);
    assert!(!result.status.success());
    assert!(text(&result).contains("incomplete"), "{}", text(&result));
}

#[test]
fn recorded_server_and_battle_config_are_authoritative() {
    let case = sample(1280, 720);
    case.write("run.json", r#"{"server":"Jp"}"#);
    let conflict = replay(&case);
    assert!(!conflict.status.success());
    assert!(text(&conflict).contains("different servers"));
    case.write(
        "run.json",
        r#"{"server":"Kr","battleConfig":{"support_mode":"First"}}"#,
    );
    let mut meta: Value =
        serde_json::from_slice(&fs::read(case.0.join("meta.json")).unwrap()).unwrap();
    meta["battleConfig"]["command_start_mode"] = json!("CardCount");
    case.write("meta.json", meta.to_string());
    let blocked = replay(&case);
    assert!(!blocked.status.success());
    assert!(text(&blocked).contains("command_start_mode"));
}

#[test]
fn first_corrupt_capture_reports_a_frame_error_without_private_values() {
    let case = sample(1280, 720);
    case.write("frames/00000000.jpg", b"unpublished invalid JPEG");
    let mut events = read_events(&case);
    let shot = events
        .iter()
        .position(|item| item["type"] == "screenshot")
        .unwrap();
    for pinch in [true, false] {
        if pinch {
            events.insert(
                shot + 1,
                json!({
                    "t":1, "type":"pinch", "performed":true,"durationMs":100,
                    "ax1":1, "ay1":2, "ax2":3, "ay2":4,
                    "bx1":5, "by1":6, "bx2":7, "by2":8
                }),
            );
        } else {
            events.remove(shot + 1);
        }
        write_events(&case, &events);
        let output = replay(&case);
        let report = text(&output);
        assert!(!output.status.success());
        assert!(
            report.contains("JPEG")
                && report.contains("frame=0ms")
                && report.contains(&format!("line {} ", shot + 1)),
            "{report}"
        );
        assert!(
            !report.contains("unpublished")
                && !report.contains("pinch")
                && !report.contains("expected Tap")
        );
    }
}
#[test]
fn copper_refill_is_verifiable_offline_without_changing_the_profile() {
    let config = json!({
        "server":"Kr","global":{"ignore_teapot_storm_pod_usage":true},
        "perServer":{"should_limit_runs":true,"limit_runs":"2","refill_resource_x":["Copper"],
                     "selected_apple":"Copper","copperApple":"3"}
    });
    let case = render(1280, 720, "auto_battle_copper_refill", config.clone());
    let output = replay(&case);
    let report = text(&output);
    assert!(output.status.success(), "{report}");
    assert!(
        report.contains("matched=21 exit=LimitRuns runs=2 refills=2"),
        "{report}"
    );
    assert_eq!(
        fs::read_to_string(case.0.join("run.json")).unwrap(),
        config.to_string()
    );
    let mut short = config;
    short["perServer"]["copperApple"] = json!("1");
    case.write("run.json", short.to_string());
    let limited = replay(&case);
    assert!(!limited.status.success());
    assert!(text(&limited).contains("APRanOut"), "{}", text(&limited));
}

#[test]
fn direct_card_shortage_matches_only_the_recorded_exit_and_completed_runs() {
    let case = sample(1280, 720);
    let mut meta: Value =
        serde_json::from_slice(&fs::read(case.0.join("meta.json")).unwrap()).unwrap();
    // Kotlin Card.kt exits before the first face-card tap when &bbb is unavailable.
    meta["battleConfig"]["autoskill_cmd"] = json!("&bbb");
    case.write("meta.json", meta.to_string());
    let mut events = read_events(&case);
    let first_card = events.iter().filter(|e| e["type"] == "tap").nth(4).unwrap()["t"]
        .as_u64()
        .unwrap();
    events.retain(|e| e["t"].as_u64().unwrap() < first_card);
    events.push(json!({"t":first_card,"type":"exit","reason":"DirectCardsUnavailable","runs":0}));
    write_events(&case, &events);
    let output = replay(&case);
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "matched=4 exit=DirectCardsUnavailable runs=0 refills=0"
    );

    for (reason, runs) in [("LimitRuns", 0), ("DirectCardsUnavailable", 1)] {
        let exit = events.last_mut().unwrap();
        exit["reason"] = json!(reason);
        exit["runs"] = json!(runs);
        write_events(&case, &events);
        let mismatch = replay(&case);
        assert!(!mismatch.status.success());
        let message = text(&mismatch);
        assert!(
            message.contains("actual exit DirectCardsUnavailable runs=0"),
            "{message}"
        );
        assert!(!message.contains("&bbb"));
    }
}

#[test]
fn copper_exhaustion_matches_the_recorded_stop_without_changing_the_budget() {
    let config = json!({
        "server":"Kr", "global":{"ignore_teapot_storm_pod_usage":true},
        "perServer":{"refill_resource_x":["Copper"],"selected_apple":"Copper","copperApple":"1"}
    });
    let case = render(1280, 720, "auto_battle_copper_exhausted", config.clone());
    let output = replay(&case);
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "matched=12 exit=APRanOut runs=1 refills=1"
    );
    assert_eq!(
        fs::read_to_string(case.0.join("run.json")).unwrap(),
        config.to_string()
    );
}
