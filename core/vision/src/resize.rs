use crate::vision_error::VisionError;

struct Entry {
    di: usize,
    si: usize,
    alpha: f32,
}

fn saturate(value: f32) -> u8 {
    value.round_ties_even().clamp(0.0, 255.0) as u8
}

fn is_integral(scale: f64) -> Option<usize> {
    let rounded = scale.round_ties_even();
    if (scale - rounded).abs() < f64::EPSILON && rounded >= 1.0 && rounded <= f64::from(i32::MAX) {
        Some(rounded as usize)
    } else {
        None
    }
}

pub(crate) fn resize_area(
    src: &[u8],
    src_width: usize,
    src_height: usize,
    channels: usize,
    dst_width: usize,
    dst_height: usize,
) -> Result<Vec<u8>, VisionError> {
    if src_width == 0 || dst_width == 0 {
        return Err(VisionError::WidthNotPositive);
    }
    if src_height == 0 || dst_height == 0 {
        return Err(VisionError::HeightNotPositive);
    }
    if !(1..=4).contains(&channels) {
        return Err(VisionError::UnsupportedChannels);
    }
    let src_len = src_width
        .checked_mul(src_height)
        .and_then(|n| n.checked_mul(channels))
        .ok_or(VisionError::SideTooLarge)?;
    if src.len() != src_len {
        return Err(VisionError::PixelCountMismatch {
            expected: src_len,
            actual: src.len(),
        });
    }
    let dst_len = dst_width
        .checked_mul(dst_height)
        .and_then(|n| n.checked_mul(channels))
        .ok_or(VisionError::SideTooLarge)?;
    if i32::try_from(dst_width).is_err() || i32::try_from(dst_height).is_err() {
        return Err(VisionError::SideTooLarge);
    }
    if src_width == dst_width && src_height == dst_height {
        return Ok(src.to_vec());
    }

    let inv_scale_x = dst_width as f64 / src_width as f64;
    let inv_scale_y = dst_height as f64 / src_height as f64;
    let scale_x = 1.0 / inv_scale_x;
    let scale_y = 1.0 / inv_scale_y;
    if scale_x < 1.0 || scale_y < 1.0 {
        return Err(VisionError::UpscaleNotSupported);
    }

    let mut out = vec![0u8; dst_len];
    match (is_integral(scale_x), is_integral(scale_y)) {
        (Some(step_x), Some(step_y)) => area_fast(
            src,
            (src_width, src_height),
            channels,
            (dst_width, dst_height),
            (step_x, step_y),
            &mut out,
        ),
        _ => area_weighted(
            src,
            (src_width, src_height),
            channels,
            (dst_width, dst_height),
            (scale_x, scale_y),
            &mut out,
        ),
    }
    Ok(out)
}

fn area_fast(
    src: &[u8],
    (src_width, src_height): (usize, usize),
    channels: usize,
    (dst_width, dst_height): (usize, usize),
    (step_x, step_y): (usize, usize),
    out: &mut [u8],
) {
    let area = step_x * step_y;
    let scale = 1.0_f32 / area as f32;
    let dwidth1 = (src_width / step_x) * channels;
    let src_row = src_width * channels;
    let dst_row = dst_width * channels;
    let halving = step_x == 2 && step_y == 2 && matches!(channels, 1 | 3 | 4);

    for dy in 0..dst_height {
        let sy0 = dy * step_y;
        if sy0 >= src_height {
            continue;
        }
        let Some(d) = out.get_mut(dy * dst_row..(dy + 1) * dst_row) else {
            continue;
        };
        let reach = if sy0 + step_y <= src_height {
            dwidth1
        } else {
            0
        };
        let row = |y: usize| src.get(y * src_row..(y + 1) * src_row).unwrap_or(&[]);

        let mut dx = 0;
        if halving {
            let (r0, r1) = (row(sy0), row(sy0 + 1));
            while dx < reach {
                let index = (dx / channels) * 2 * channels + dx % channels;
                let sum = u32::from(r0.get(index).copied().unwrap_or(0))
                    + u32::from(r0.get(index + channels).copied().unwrap_or(0))
                    + u32::from(r1.get(index).copied().unwrap_or(0))
                    + u32::from(r1.get(index + channels).copied().unwrap_or(0));
                if let Some(slot) = d.get_mut(dx) {
                    *slot = ((sum + 2) >> 2) as u8;
                }
                dx += 1;
            }
        } else {
            while dx < reach {
                let x0 = (dx / channels) * step_x * channels + dx % channels;
                let mut sum: i64 = 0;
                for sy in 0..step_y {
                    let r = row(sy0 + sy);
                    for sx in 0..step_x {
                        sum += i64::from(r.get(x0 + sx * channels).copied().unwrap_or(0));
                    }
                }
                if let Some(slot) = d.get_mut(dx) {
                    *slot = saturate(sum as f32 * scale);
                }
                dx += 1;
            }
        }

        while dx < dst_row {
            let x0 = (dx / channels) * step_x * channels + dx % channels;
            if x0 >= src_row {
                if let Some(slot) = d.get_mut(dx) {
                    *slot = 0;
                }
                dx += 1;
                continue;
            }
            let mut sum: i64 = 0;
            let mut count: i64 = 0;
            for sy in 0..step_y {
                if sy0 + sy >= src_height {
                    break;
                }
                let r = row(sy0 + sy);
                let mut sx = 0;
                while sx < step_x * channels {
                    if x0 + sx >= src_row {
                        break;
                    }
                    sum += i64::from(r.get(x0 + sx).copied().unwrap_or(0));
                    count += 1;
                    sx += channels;
                }
            }
            if let Some(slot) = d.get_mut(dx) {
                *slot = if count == 0 {
                    0
                } else {
                    saturate(sum as f32 / count as f32)
                };
            }
            dx += 1;
        }
    }
}

fn axis_table(src: usize, dst: usize, channels: usize, scale: f64) -> Vec<Entry> {
    let mut table = Vec::new();
    for dx in 0..dst {
        let fsx1 = dx as f64 * scale;
        let fsx2 = fsx1 + scale;
        let cell_width = scale.min(src as f64 - fsx1);

        let mut sx1 = fsx1.ceil() as i64;
        let mut sx2 = fsx2.floor() as i64;
        sx2 = sx2.min(src as i64 - 1);
        sx1 = sx1.min(sx2);

        if sx1 as f64 - fsx1 > 1e-3 {
            table.push(Entry {
                di: dx * channels,
                si: ((sx1 - 1).max(0) as usize) * channels,
                alpha: ((sx1 as f64 - fsx1) / cell_width) as f32,
            });
        }
        let mut sx = sx1;
        while sx < sx2 {
            table.push(Entry {
                di: dx * channels,
                si: (sx.max(0) as usize) * channels,
                alpha: (1.0 / cell_width) as f32,
            });
            sx += 1;
        }
        if fsx2 - sx2 as f64 > 1e-3 {
            table.push(Entry {
                di: dx * channels,
                si: (sx2.max(0) as usize) * channels,
                alpha: ((fsx2 - sx2 as f64).min(1.0).min(cell_width) / cell_width) as f32,
            });
        }
    }
    table
}

fn area_weighted(
    src: &[u8],
    (src_width, src_height): (usize, usize),
    channels: usize,
    (dst_width, dst_height): (usize, usize),
    (scale_x, scale_y): (f64, f64),
    out: &mut [u8],
) {
    let xtab = axis_table(src_width, dst_width, channels, scale_x);
    let ytab = axis_table(src_height, dst_height, 1, scale_y);
    let src_row = src_width * channels;
    let dst_row = dst_width * channels;

    let mut buf = vec![0.0_f32; dst_row];
    let mut sum = vec![0.0_f32; dst_row];
    let mut prev_dy = ytab.first().map_or(0, |e| e.di);

    let mut flush = |dy: usize, sum: &[f32]| {
        if let Some(d) = out.get_mut(dy * dst_row..(dy + 1) * dst_row) {
            for (slot, value) in d.iter_mut().zip(sum) {
                *slot = saturate(*value);
            }
        }
    };

    for entry in &ytab {
        let beta = entry.alpha;
        let dy = entry.di;
        let s = src
            .get(entry.si * src_row..(entry.si + 1) * src_row)
            .unwrap_or(&[]);

        buf.fill(0.0);
        for x in &xtab {
            for c in 0..channels {
                let value = f32::from(s.get(x.si + c).copied().unwrap_or(0));
                if let Some(slot) = buf.get_mut(x.di + c) {
                    *slot += value * x.alpha;
                }
            }
        }

        if dy != prev_dy {
            flush(prev_dy, &sum);
            for (s, b) in sum.iter_mut().zip(&buf) {
                *s = beta * *b;
            }
            prev_dy = dy;
        } else {
            for (s, b) in sum.iter_mut().zip(&buf) {
                *s += beta * *b;
            }
        }
    }
    flush(prev_dy, &sum);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        src: &[u8],
        (sw, sh): (usize, usize),
        channels: usize,
        (dw, dh): (usize, usize),
    ) -> Vec<u8> {
        resize_area(src, sw, sh, channels, dw, dh).unwrap()
    }

    #[test]
    fn halving_rounds_half_up_like_opencv_vector_path() {
        assert_eq!(run(&[0, 0, 0, 2], (2, 2), 1, (1, 1)), [1]);
        assert_eq!(run(&[5, 5, 0, 0], (2, 2), 1, (1, 1)), [3]);
        assert_eq!(run(&[255, 255, 255, 254], (2, 2), 1, (1, 1)), [255]);
    }

    #[test]
    fn other_integer_scales_round_half_even_through_a_float() {
        assert_eq!(run(&[0, 0, 0, 2], (4, 1), 1, (1, 1)), [0]);
        assert_eq!(run(&[0, 0, 0, 6], (4, 1), 1, (1, 1)), [2]);
        assert_eq!(run(&[0, 0, 0, 10], (4, 1), 1, (1, 1)), [2]);
        assert_eq!(run(&[1, 2, 3, 4, 5, 6, 7, 8, 9], (3, 3), 1, (1, 1)), [5]);
        assert_eq!(run(&[0, 0, 0, 0, 0, 0, 0, 0, 14], (3, 3), 1, (1, 1)), [2]);
    }

    #[test]
    fn a_fractional_scale_weights_the_border_cell() {
        assert_eq!(run(&[0, 30, 60], (3, 1), 1, (2, 1)), [10, 50]);
        assert_eq!(run(&[0, 30, 60], (1, 3), 1, (1, 2)), [10, 50]);
    }

    #[test]
    fn channels_are_independent() {
        let src = [0, 10, 20, 30, 40, 50, 60, 70, 80];
        assert_eq!(run(&src, (3, 1), 3, (2, 1)), [10, 20, 30, 50, 60, 70]);
        assert_eq!(run(&[1, 2, 3, 3, 4, 5], (2, 1), 3, (1, 1)), [2, 3, 4]);
        let halved = [1, 2, 3, 1, 2, 3, 3, 4, 5, 3, 4, 5];
        assert_eq!(run(&halved, (2, 2), 3, (1, 1)), [2, 3, 4]);
    }

    #[test]
    fn the_same_size_is_a_copy_and_upscaling_is_refused() {
        let src = [9, 8, 7, 6];
        assert_eq!(run(&src, (2, 2), 1, (2, 2)), src);
        assert_eq!(
            resize_area(&src, 2, 2, 1, 4, 4),
            Err(VisionError::UpscaleNotSupported)
        );
        assert_eq!(
            resize_area(&src, 2, 2, 1, 1, 3),
            Err(VisionError::UpscaleNotSupported)
        );
    }

    #[test]
    fn bad_arguments_are_errors() {
        assert_eq!(
            resize_area(&[], 0, 2, 1, 1, 1),
            Err(VisionError::WidthNotPositive)
        );
        assert_eq!(
            resize_area(&[0; 4], 2, 2, 1, 1, 0),
            Err(VisionError::HeightNotPositive)
        );
        assert_eq!(
            resize_area(&[0; 3], 2, 2, 1, 1, 1),
            Err(VisionError::PixelCountMismatch {
                expected: 4,
                actual: 3
            })
        );
        assert_eq!(
            resize_area(&[0; 4], 2, 2, 0, 1, 1),
            Err(VisionError::UnsupportedChannels)
        );
        assert_eq!(
            resize_area(&[0; 4], 2, 2, 5, 1, 1),
            Err(VisionError::UnsupportedChannels)
        );
    }

    #[test]
    fn a_constant_image_stays_constant_in_every_path() {
        for (src, dst) in [
            ((7, 5), (3, 2)),
            ((8, 8), (4, 4)),
            ((9, 9), (3, 3)),
            ((10, 7), (4, 3)),
        ] {
            let flat = vec![123_u8; src.0 * src.1];
            let out = run(&flat, src, 1, dst);
            assert!(out.iter().all(|&p| p == 123), "{src:?} -> {dst:?}: {out:?}");
        }
    }
}
