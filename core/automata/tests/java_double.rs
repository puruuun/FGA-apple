#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use automata::kotlin_math::kotlin_double_to_string;
use common::expected;

#[test]
fn double_to_string_matches_java() {
    let lines = expected("java_double");
    assert!(lines.len() > 500, "{}", lines.len());
    let mismatches: Vec<String> = lines
        .iter()
        .filter_map(|line| {
            let (bits, java) = line.split_once(' ').unwrap();
            let value = f64::from_bits(u64::from_str_radix(bits, 16).unwrap());
            let rust = kotlin_double_to_string(value);
            (rust != java).then(|| format!("{bits}: java {java} rust {rust}"))
        })
        .collect();
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}
