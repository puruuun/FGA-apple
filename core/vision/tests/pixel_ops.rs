#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use vision::{ColorImage, CvPattern, GrayImage, PixelLayout};

const SIMILARITY: f64 = 0.8;
const FURTHER_MATCHES: usize = 3;
const NO_THRESHOLD: f64 = -2.0;
const TOLERANCE: f64 = 0.01;

#[derive(Deserialize)]
struct Hit {
    score: f64,
    x: i32,
    y: i32,
}

#[derive(Deserialize)]
struct Box {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[derive(Deserialize)]
struct Match {
    template: String,
    masked: bool,
    region: Box,
    best: Hit,
    further: Vec<Hit>,
}

#[derive(Deserialize)]
struct Size {
    width: usize,
    height: usize,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    source: Size,
    target: Size,
    matches: Vec<Match>,
}

#[derive(Deserialize)]
struct Extreme {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    #[serde(rename = "isWhite")]
    is_white: bool,
    #[serde(rename = "isBlack")]
    is_black: bool,
}

#[derive(Deserialize)]
struct Threshold {
    value: f64,
    #[serde(rename = "firstWhite")]
    first_white: usize,
}

#[derive(Deserialize)]
struct GrayTable {
    fnv1a64: String,
    side: usize,
}

#[derive(Deserialize)]
struct Document {
    cases: Vec<Case>,
    extremes: Vec<Extreme>,
    #[serde(rename = "grayTable")]
    gray_table: GrayTable,
    levels: String,
    thresholds: Vec<Threshold>,
}

fn pixels_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/synthetic/pixels")
}

fn document() -> Document {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/golden/pixels/pixel_ops.json");
    serde_json::from_reader(BufReader::new(File::open(path).unwrap())).unwrap()
}

fn decode(path: &Path) -> (png::ColorType, usize, usize, Vec<u8>) {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info().unwrap();
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buffer).unwrap();
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    buffer.truncate(info.buffer_size());
    (
        info.color_type,
        info.width as usize,
        info.height as usize,
        buffer,
    )
}

fn read_gray(path: &Path) -> GrayImage {
    let (color, width, height, data) = decode(path);
    assert_eq!(color, png::ColorType::Grayscale, "{}", path.display());
    GrayImage::new(width, height, data).unwrap()
}

fn read_rgba(path: &Path) -> (usize, usize, Vec<u8>) {
    let (color, width, height, data) = decode(path);
    assert_eq!(color, png::ColorType::Rgba, "{}", path.display());
    (width, height, data)
}

fn read_bgr(path: &Path) -> ColorImage {
    let (color, width, height, data) = decode(path);
    assert_eq!(color, png::ColorType::Rgb, "{}", path.display());
    ColorImage::from_pixels(PixelLayout::Rgb, width, height, width * 3, &data).unwrap()
}

fn reference(name: &str, part: &str) -> PathBuf {
    pixels_dir()
        .join("opencv")
        .join(format!("{name}.{part}.png"))
}

fn input(name: &str) -> PathBuf {
    pixels_dir().join("input").join(format!("{name}.png"))
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325_u64, |hash, &b| {
        (hash ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

struct Difference {
    differing: usize,
    largest: u8,
}

fn compare(a: &[u8], b: &[u8]) -> Difference {
    assert_eq!(a.len(), b.len());
    let mut differing = 0;
    let mut largest = 0;
    for (x, y) in a.iter().zip(b) {
        let d = x.abs_diff(*y);
        if d > 0 {
            differing += 1;
        }
        largest = largest.max(d);
    }
    Difference { differing, largest }
}

const MAX_LEVEL_DIFFERENCE: u8 = 1;
const MEASURED_DIFFERING_VALUES: usize = 0;

#[test]
fn gray_conversion_equals_opencv_for_every_rgb_value_in_every_layout() {
    let document = document();
    let side = document.gray_table.side;
    let total = side * side;
    let mut table = vec![0u8; total * 4];
    for (i, pixel) in table.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *pixel = [(i >> 16) as u8, (i >> 8) as u8, i as u8, (i % 251) as u8];
    }
    let expected = &document.gray_table.fnv1a64;
    let rgba = GrayImage::from_pixels(PixelLayout::Rgba, side, side, side * 4, &table).unwrap();
    assert_eq!(
        &format!("{:016x}", fnv1a64(rgba.pixels())),
        expected,
        "Rgba"
    );

    for pixel in table.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let bgra = GrayImage::from_pixels(PixelLayout::Bgra, side, side, side * 4, &table).unwrap();
    assert_eq!(
        &format!("{:016x}", fnv1a64(bgra.pixels())),
        expected,
        "Bgra"
    );

    let bgr: Vec<u8> = table
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let from_bgr = GrayImage::from_pixels(PixelLayout::Bgr, side, side, side * 3, &bgr).unwrap();
    assert_eq!(
        &format!("{:016x}", fnv1a64(from_bgr.pixels())),
        expected,
        "Bgr"
    );

    let rgb: Vec<u8> = bgr
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect();
    let from_rgb = GrayImage::from_pixels(PixelLayout::Rgb, side, side, side * 3, &rgb).unwrap();
    assert_eq!(
        &format!("{:016x}", fnv1a64(from_rgb.pixels())),
        expected,
        "Rgb"
    );

    let color = ColorImage::new(side, side, bgr).unwrap();
    assert_eq!(
        &format!("{:016x}", fnv1a64(color.to_gray().pixels())),
        expected,
        "ColorImage"
    );
}

#[test]
fn gray_of_captures_equals_opencv_bit_for_bit() {
    let document = document();
    for case in &document.cases {
        let (width, height, rgba) = read_rgba(&input(&case.name));
        assert_eq!((width, height), (case.source.width, case.source.height));
        let expected = read_gray(&reference(&case.name, "gray"));

        let gray =
            GrayImage::from_pixels(PixelLayout::Rgba, width, height, width * 4, &rgba).unwrap();
        assert_eq!(gray, expected, "{} Rgba", case.name);

        let mut swapped = rgba.clone();
        for pixel in swapped.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let bgra =
            GrayImage::from_pixels(PixelLayout::Bgra, width, height, width * 4, &swapped).unwrap();
        assert_eq!(bgra, expected, "{} Bgra", case.name);

        let stride = width * 4 + 12;
        let mut padded = vec![0xA5_u8; stride * height];
        for (row, line) in rgba.chunks_exact(width * 4).enumerate() {
            padded[row * stride..row * stride + width * 4].copy_from_slice(line);
        }
        let strided =
            GrayImage::from_pixels(PixelLayout::Rgba, width, height, stride, &padded).unwrap();
        assert_eq!(strided, expected, "{} stride", case.name);

        let color =
            ColorImage::from_pixels(PixelLayout::Rgba, width, height, width * 4, &rgba).unwrap();
        assert_eq!(color.to_gray(), expected, "{} via BGR", case.name);
    }
}

#[test]
fn resized_gray_is_within_one_level_and_the_differing_pixels_are_pinned() {
    let document = document();
    let mut report = Vec::new();
    for case in &document.cases {
        let source = read_gray(&reference(&case.name, "gray"));
        let expected = read_gray(&reference(&case.name, "resized_gray"));
        let resized = source
            .resize(case.target.width, case.target.height)
            .unwrap();
        assert_eq!(
            (resized.width(), resized.height()),
            (expected.width(), expected.height()),
            "{}",
            case.name
        );
        let difference = compare(resized.pixels(), expected.pixels());
        report.push(format!(
            "{}: {} of {} differ, largest {}",
            case.name,
            difference.differing,
            expected.pixels().len(),
            difference.largest
        ));
        assert!(
            difference.largest <= MAX_LEVEL_DIFFERENCE,
            "{}: largest {}",
            case.name,
            difference.largest
        );
        assert!(
            difference.differing == MEASURED_DIFFERING_VALUES,
            "{}: {} pixels differ",
            case.name,
            difference.differing
        );
    }
    println!("{}", report.join("\n"));
}

#[test]
fn resized_color_is_within_one_level_and_the_differing_values_are_pinned() {
    let document = document();
    let mut report = Vec::new();
    for case in &document.cases {
        let (width, height, rgba) = read_rgba(&input(&case.name));
        let color =
            ColorImage::from_pixels(PixelLayout::Rgba, width, height, width * 4, &rgba).unwrap();
        let expected = read_bgr(&reference(&case.name, "resized_bgr"));
        let resized = color.resize(case.target.width, case.target.height).unwrap();
        let difference = compare(resized.bgr(), expected.bgr());
        report.push(format!(
            "{}: {} of {} values differ, largest {}",
            case.name,
            difference.differing,
            expected.bgr().len(),
            difference.largest
        ));
        assert!(
            difference.largest <= MAX_LEVEL_DIFFERENCE,
            "{}: largest {}",
            case.name,
            difference.largest
        );
        assert!(
            difference.differing == MEASURED_DIFFERING_VALUES,
            "{}: {} values differ",
            case.name,
            difference.differing
        );
    }
    println!("{}", report.join("\n"));
}

#[test]
fn identity_resize_is_a_copy() {
    let document = document();
    let case = document
        .cases
        .iter()
        .find(|c| c.name == "identity")
        .unwrap();
    let source = read_gray(&reference(&case.name, "gray"));
    assert_eq!(
        source.resize(source.width(), source.height()).unwrap(),
        source
    );
}

#[test]
fn capture_to_match_agrees_with_opencv_end_to_end() {
    let document = document();
    let templates = pixels_dir().join("../templates");
    let mut checked = 0;
    let mut largest = 0.0_f64;
    for case in &document.cases {
        let (width, height, rgba) = read_rgba(&input(&case.name));
        let gray =
            GrayImage::from_pixels(PixelLayout::Rgba, width, height, width * 4, &rgba).unwrap();
        let frame = CvPattern::new(gray.resize(case.target.width, case.target.height).unwrap());
        for found in &case.matches {
            let image = read_gray(&templates.join(&found.template));
            let template = if found.masked {
                let mask_name = format!("{}.mask.png", found.template.trim_end_matches(".png"));
                CvPattern::with_mask(image, read_gray(&templates.join(mask_name))).unwrap()
            } else {
                CvPattern::new(image)
            };
            let region = &found.region;
            let cropped = frame
                .crop(region.x, region.y, region.width, region.height)
                .unwrap();
            let label = format!("{} {}", case.name, found.template);

            let best = cropped
                .find_matches(&template, NO_THRESHOLD)
                .unwrap()
                .next()
                .unwrap_or_else(|| panic!("{label}: no best match"));
            let (x, y) = (region.x + best.x, region.y + best.y);
            let diff = (best.score - found.best.score).abs();
            largest = largest.max(diff);
            assert!(
                diff <= TOLERANCE && (x, y) == (found.best.x, found.best.y),
                "{label}: best ({x}, {y}) {} expected ({}, {}) {}",
                best.score,
                found.best.x,
                found.best.y,
                found.best.score
            );

            let yielded: Vec<_> = cropped
                .find_matches(&template, SIMILARITY)
                .unwrap()
                .take(FURTHER_MATCHES + 1)
                .collect();
            let expected: Vec<&Hit> = if found.best.score >= SIMILARITY {
                std::iter::once(&found.best).chain(&found.further).collect()
            } else {
                Vec::new()
            };
            assert_eq!(yielded.len(), expected.len(), "{label}: {yielded:?}");
            for (got, want) in yielded.iter().zip(&expected) {
                let diff = (got.score - want.score).abs();
                largest = largest.max(diff);
                assert!(
                    diff <= TOLERANCE && (region.x + got.x, region.y + got.y) == (want.x, want.y),
                    "{label}: {got:?} expected ({}, {}) {}",
                    want.x,
                    want.y,
                    want.score
                );
            }
            println!(
                "{label}: best {} vs {} at ({x}, {y})",
                best.score, found.best.score
            );
            checked += 1;
        }
    }
    println!("{checked} end-to-end matches, largest score difference {largest}");
    assert_eq!(checked, 17);
}

#[test]
fn threshold_matches_opencv_on_every_gray_level() {
    let document = document();
    let levels = read_gray(&pixels_dir().join(&document.levels));
    for threshold in &document.thresholds {
        let result = levels.threshold(threshold.value);
        let first = result.row(0).iter().position(|&p| p == 255).unwrap_or(256);
        assert_eq!(first, threshold.first_white, "value {}", threshold.value);
        for (x, &p) in result.row(0).iter().enumerate() {
            assert_eq!(
                p,
                if x >= first { 255 } else { 0 },
                "value {} x {x}",
                threshold.value
            );
        }
        for (x, &p) in result.row(1).iter().enumerate() {
            let mirrored = 255 - x;
            assert_eq!(
                p,
                if mirrored >= first { 255 } else { 0 },
                "value {} x {x}",
                threshold.value
            );
        }
    }
}

#[test]
fn white_and_black_agree_with_opencv_on_every_crop() {
    let document = document();
    let levels = read_gray(&pixels_dir().join(&document.levels));
    assert!(document.extremes.len() > 100);
    let mut trues = (0, 0);
    for e in &document.extremes {
        let crop = levels.crop(e.x, e.y, e.width, e.height).unwrap();
        assert_eq!(
            crop.is_white(),
            e.is_white,
            "white {} {} {} {}",
            e.x,
            e.y,
            e.width,
            e.height
        );
        assert_eq!(
            crop.is_black(),
            e.is_black,
            "black {} {} {} {}",
            e.x,
            e.y,
            e.width,
            e.height
        );
        trues.0 += usize::from(e.is_white);
        trues.1 += usize::from(e.is_black);
    }
    assert!(trues.0 > 0 && trues.1 > 0);
}

#[derive(Deserialize)]
struct RealCase {
    name: String,
    kind: String,
    seed: u64,
    source: Size,
    target: Size,
    #[serde(rename = "grayFnv1a64")]
    gray_hash: String,
    #[serde(rename = "bgrFnv1a64")]
    bgr_hash: String,
}

#[derive(Deserialize)]
struct EmptyImage {
    #[serde(rename = "isWhite")]
    is_white: bool,
    #[serde(rename = "isBlack")]
    is_black: bool,
}

#[derive(Deserialize)]
struct RealSize {
    cases: Vec<RealCase>,
    #[serde(rename = "emptyImage")]
    empty_image: EmptyImage,
}

fn real_size() -> RealSize {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/golden/pixels/real_size.json");
    serde_json::from_reader(BufReader::new(File::open(path).unwrap())).unwrap()
}

struct Xorshift(u64);

impl Xorshift {
    fn next_byte(&mut self) -> u8 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let long = self.0.wrapping_mul(2685821657736338717);
        ((long >> 33) % 256) as u8
    }
}

fn noise_rgba(seed: u64, width: usize, height: usize) -> Vec<u8> {
    let mut rng = Xorshift(seed);
    let mut bytes = Vec::with_capacity(width * height * 4);
    for _ in 0..width * height {
        let rgb = [rng.next_byte(), rng.next_byte(), rng.next_byte()];
        bytes.extend_from_slice(&rgb);
        bytes.push(255);
    }
    bytes
}

#[test]
fn real_size_resizes_equal_the_hashes_of_opencv_output() {
    let document = real_size();
    assert_eq!(
        document.cases.iter().filter(|c| c.kind == "screen").count(),
        11
    );
    assert!(document.cases.iter().any(|c| c.kind == "near_integer"));
    for case in &document.cases {
        let rgba = noise_rgba(case.seed, case.source.width, case.source.height);
        let color = ColorImage::from_pixels(
            PixelLayout::Rgba,
            case.source.width,
            case.source.height,
            case.source.width * 4,
            &rgba,
        )
        .unwrap();
        let gray = color
            .to_gray()
            .resize(case.target.width, case.target.height)
            .unwrap();
        assert_eq!(
            format!("{:016x}", fnv1a64(gray.pixels())),
            case.gray_hash,
            "{} gray",
            case.name
        );
        let resized = color.resize(case.target.width, case.target.height).unwrap();
        assert_eq!(
            format!("{:016x}", fnv1a64(resized.bgr())),
            case.bgr_hash,
            "{} bgr",
            case.name
        );
    }
}

#[test]
fn an_empty_image_is_black_and_not_white_as_in_opencv() {
    let document = real_size();
    let empty = GrayImage::new(0, 0, Vec::new()).unwrap();
    assert_eq!(empty.is_white(), document.empty_image.is_white);
    assert_eq!(empty.is_black(), document.empty_image.is_black);
    assert!(document.empty_image.is_black && !document.empty_image.is_white);
}
