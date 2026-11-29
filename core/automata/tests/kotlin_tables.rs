#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use automata::TextLineOcrOptions;
use automata::kotlin_duration::{times, to_delay_millis};
use common::expected;

fn in_whole_nanoseconds(duration: Duration) -> i64 {
    i64::try_from(duration.as_nanos()).unwrap_or(i64::MAX)
}

#[test]
fn duration_times_and_delay_match_kotlin() {
    let lines = expected("kotlin_duration");
    assert!(lines.len() > 20, "{lines:?}");
    for line in lines {
        let fields: Vec<&str> = line.split(' ').collect();
        match fields.as_slice() {
            ["times", nanos, scale, result] => {
                let duration = Duration::from_nanos(nanos.parse().unwrap());
                let scale: f64 = scale.parse().unwrap();
                let actual = in_whole_nanoseconds(times(duration, scale).unwrap());
                assert_eq!(actual.to_string(), *result, "{line}");
            }
            ["delay", nanos, millis] => {
                let actual = to_delay_millis(Duration::from_nanos(nanos.parse().unwrap()));
                assert_eq!(actual.to_string(), *millis, "{line}");
            }
            _ => panic!("unexpected line {line}"),
        }
    }
}

fn ocr_case(name: &str) -> TextLineOcrOptions {
    let d = TextLineOcrOptions::default();
    match name {
        "default" => d,
        "jpn" => TextLineOcrOptions {
            language: "jpn_weekly".to_owned(),
            ..d
        },
        "kor" => TextLineOcrOptions {
            language: "kor_weekly".to_owned(),
            ..d
        },
        "unknown language" => TextLineOcrOptions {
            language: "kor".to_owned(),
            ..d
        },
        "scale 0" => TextLineOcrOptions { scale: 0, ..d },
        "scale 3" => TextLineOcrOptions { scale: 3, ..d },
        "horizontal 0" => TextLineOcrOptions {
            horizontal_scale: 0.0,
            ..d
        },
        "horizontal nan" => TextLineOcrOptions {
            horizontal_scale: f64::NAN,
            ..d
        },
        "horizontal inf" => TextLineOcrOptions {
            horizontal_scale: f64::INFINITY,
            ..d
        },
        "threshold 0" => TextLineOcrOptions {
            threshold: 0.0,
            ..d
        },
        "threshold 1" => TextLineOcrOptions {
            threshold: 1.0,
            ..d
        },
        "threshold negative" => TextLineOcrOptions {
            threshold: -0.1,
            ..d
        },
        "threshold over" => TextLineOcrOptions {
            threshold: 1.1,
            ..d
        },
        "threshold nan" => TextLineOcrOptions {
            threshold: f64::NAN,
            ..d
        },
        "padding negative" => TextLineOcrOptions { padding: -1, ..d },
        "raw and fill" => TextLineOcrOptions {
            raw_grayscale: true,
            fill_outline: true,
            ..d
        },
        "raw only" => TextLineOcrOptions {
            raw_grayscale: true,
            ..d
        },
        "fill only" => TextLineOcrOptions {
            fill_outline: true,
            ..d
        },
        _ => panic!("unknown case {name}"),
    }
}

#[test]
fn ocr_option_checks_match_kotlin() {
    let lines = expected("ocr_options");
    assert!(lines.len() > 10, "{lines:?}");
    for line in lines {
        if let Some(fields) = line.strip_prefix("defaults ") {
            let d = TextLineOcrOptions::default();
            let rust = format!(
                "TextLineOcrOptions(scale={}, threshold={:?}, fillOutline={}, padding={}, allowedCharacters={}, invert={}, rawGrayscale={}, horizontalScale={:?}, language={})",
                d.scale,
                d.threshold,
                d.fill_outline,
                d.padding,
                d.allowed_characters,
                d.invert,
                d.raw_grayscale,
                d.horizontal_scale,
                d.language
            );
            assert_eq!(rust, fields);
            continue;
        }
        let (name, outcome) = line.rsplit_once(' ').unwrap();
        let actual = if ocr_case(name).checked().is_ok() {
            "ok"
        } else {
            "fail"
        };
        assert_eq!(actual, outcome, "{line}");
    }
}
