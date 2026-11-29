#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use automata::{AutomataResult, Pattern, Size, VisionPattern};
use common::expected;
use vision::{CvPattern, GrayImage};

fn gray(spec: &str) -> VisionPattern {
    let parts: Vec<&str> = spec.split(':').collect();
    let number = |i: usize| -> i64 { parts[i].parse().unwrap() };
    let (width, height) = if parts[0] == "noise" {
        (number(2) as usize, number(3) as usize)
    } else {
        (number(1) as usize, number(2) as usize)
    };
    let mut pixels = vec![0_u8; width * height];
    match parts[0] {
        "noise" => {
            let mut state = number(1) as u64;
            for pixel in &mut pixels {
                state = (state * 1_103_515_245 + 12_345) & 0x7fff_ffff;
                *pixel = (state >> 16) as u8;
            }
        }
        "ramp" => {
            let (lo, hi) = (number(3), number(4));
            let span = (width as i64 + height as i64 - 2).max(1);
            for y in 0..height {
                for x in 0..width {
                    pixels[y * width + x] = (lo + (x + y) as i64 * (hi - lo) / span) as u8;
                }
            }
        }
        "const" => pixels.fill(number(3) as u8),
        other => panic!("unknown image {other}"),
    }
    VisionPattern::new(
        CvPattern::new(GrayImage::new(width, height, pixels).unwrap()),
        "img",
    )
}

fn hex(pattern: &VisionPattern) -> String {
    pattern.gray_pixels().unwrap().map_or_else(
        || "none".to_owned(),
        |pixels| pixels.iter().map(|p| format!("{p:02x}")).collect(),
    )
}

fn size(text: &str) -> Size {
    let (width, height) = text.split_once('x').unwrap();
    Size::new(width.parse().unwrap(), height.parse().unwrap()).unwrap()
}

fn or_error(result: AutomataResult<String>) -> String {
    result.unwrap_or_else(|_| "error".to_owned())
}

#[test]
fn pixel_operations_match_the_original() {
    let lines = expected("vision_pattern_ops");
    assert!(lines.len() > 50, "{}", lines.len());
    for line in lines {
        let fields: Vec<&str> = line.split(' ').collect();
        let actual = match fields[0] {
            "white" => format!(
                "white {} {}",
                fields[1],
                or_error(gray(fields[1]).is_white().map(|b| b.to_string()))
            ),
            "black" => format!(
                "black {} {}",
                fields[1],
                or_error(gray(fields[1]).is_black().map(|b| b.to_string()))
            ),
            "threshold" => {
                let value: f64 = fields[2].parse().unwrap();
                match gray(fields[1]).threshold(value) {
                    Ok(t) => format!(
                        "threshold {} {} {} {}x{} {}",
                        fields[1],
                        fields[2],
                        t.tag(),
                        t.width(),
                        t.height(),
                        hex(&t)
                    ),
                    Err(_) => format!("threshold {} {} error", fields[1], fields[2]),
                }
            }
            "resize" => match gray(fields[1]).resize(size(fields[2])) {
                Ok(r) => format!(
                    "resize {} {} {} {}x{} {}",
                    fields[1],
                    fields[2],
                    r.tag(),
                    r.width(),
                    r.height(),
                    hex(&r)
                ),
                Err(_) => format!("resize {} {} error", fields[1], fields[2]),
            },
            "resizeInto" => {
                let mut target = VisionPattern::blank().unwrap();
                target.set_tag("target");
                match gray(fields[1]).resize_into(&mut target, size(fields[2])) {
                    Ok(()) => format!(
                        "resizeInto {} {} {} {}x{} {}",
                        fields[1],
                        fields[2],
                        target.tag(),
                        target.width(),
                        target.height(),
                        hex(&target)
                    ),
                    Err(_) => format!("resizeInto {} {} error", fields[1], fields[2]),
                }
            }
            other => panic!("unknown operation {other}"),
        };
        assert_eq!(actual, line);
    }
}
