use std::time::{Duration, Instant};

use vision::{ColorImage, GrayImage, PixelLayout};

const WIDTH: usize = 2622;
const HEIGHT: usize = 1206;
const TARGET_WIDTH: usize = 1565;
const TARGET_HEIGHT: usize = 720;
const RUNS: usize = 21;

fn noise(len: usize) -> Vec<u8> {
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    (0..len)
        .map(|_| {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            (state.wrapping_mul(2_685_821_657_736_338_717) >> 56) as u8
        })
        .collect()
}

fn median<T>(mut work: impl FnMut() -> T) -> Duration {
    let mut times = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let start = Instant::now();
        std::hint::black_box(work());
        times.push(start.elapsed());
    }
    times.sort();
    times.get(RUNS / 2).copied().unwrap_or_default()
}

fn main() -> Result<(), vision::VisionError> {
    let rgba = noise(WIDTH * HEIGHT * 4);
    let gray = GrayImage::from_pixels(PixelLayout::Rgba, WIDTH, HEIGHT, WIDTH * 4, &rgba)?;
    let color = ColorImage::from_pixels(PixelLayout::Rgba, WIDTH, HEIGHT, WIDTH * 4, &rgba)?;

    let to_gray =
        median(|| GrayImage::from_pixels(PixelLayout::Rgba, WIDTH, HEIGHT, WIDTH * 4, &rgba));
    let resize = median(|| gray.resize(TARGET_WIDTH, TARGET_HEIGHT));
    let both = median(|| {
        GrayImage::from_pixels(PixelLayout::Rgba, WIDTH, HEIGHT, WIDTH * 4, &rgba)
            .and_then(|g| g.resize(TARGET_WIDTH, TARGET_HEIGHT))
    });
    let to_bgr =
        median(|| ColorImage::from_pixels(PixelLayout::Rgba, WIDTH, HEIGHT, WIDTH * 4, &rgba));
    let resize_bgr = median(|| color.resize(TARGET_WIDTH, TARGET_HEIGHT));

    println!("rgba to gray {to_gray:?}");
    println!("gray resize {resize:?}");
    println!("rgba to gray and resize {both:?}");
    println!("rgba to bgr {to_bgr:?}");
    println!("bgr resize {resize_bgr:?}");
    Ok(())
}
