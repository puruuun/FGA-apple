use crate::gray_image::GrayImage;
use crate::resize::resize_area;
use crate::vision_error::VisionError;

const R2Y: u32 = 9798;
const G2Y: u32 = 19235;
const B2Y: u32 = 3735;
const GRAY_SHIFT: u32 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelLayout {
    Rgba,
    Bgra,
    Rgb,
    Bgr,
}

impl PixelLayout {
    pub const fn channels(self) -> usize {
        match self {
            PixelLayout::Rgba | PixelLayout::Bgra => 4,
            PixelLayout::Rgb | PixelLayout::Bgr => 3,
        }
    }

    const fn blue_offset(self) -> usize {
        match self {
            PixelLayout::Rgba | PixelLayout::Rgb => 2,
            PixelLayout::Bgra | PixelLayout::Bgr => 0,
        }
    }

    const fn red_offset(self) -> usize {
        match self {
            PixelLayout::Rgba | PixelLayout::Rgb => 0,
            PixelLayout::Bgra | PixelLayout::Bgr => 2,
        }
    }
}

fn cv_floor(value: f64) -> i32 {
    let rounded = value.round_ties_even();
    let nearest =
        if rounded.is_nan() || rounded < f64::from(i32::MIN) || rounded > f64::from(i32::MAX) {
            i32::MIN
        } else {
            rounded as i32
        };
    nearest.wrapping_sub(i32::from(value < f64::from(nearest)))
}

pub fn gray_of(red: u8, green: u8, blue: u8) -> u8 {
    let sum = u32::from(blue) * B2Y + u32::from(green) * G2Y + u32::from(red) * R2Y;
    ((sum + (1 << (GRAY_SHIFT - 1))) >> GRAY_SHIFT) as u8
}

fn check_buffer(
    layout: PixelLayout,
    width: usize,
    height: usize,
    row_stride: usize,
    data: &[u8],
) -> Result<usize, VisionError> {
    if i32::try_from(width).is_err() || i32::try_from(height).is_err() {
        return Err(VisionError::SideTooLarge);
    }
    let row = width
        .checked_mul(layout.channels())
        .ok_or(VisionError::SideTooLarge)?;
    if row_stride < row {
        return Err(VisionError::StrideTooSmall);
    }
    let needed = if height == 0 || width == 0 {
        0
    } else {
        row_stride
            .checked_mul(height - 1)
            .and_then(|n| n.checked_add(row))
            .ok_or(VisionError::SideTooLarge)?
    };
    if data.len() < needed {
        return Err(VisionError::PixelCountMismatch {
            expected: needed,
            actual: data.len(),
        });
    }
    Ok(row)
}

impl GrayImage {
    pub fn from_pixels(
        layout: PixelLayout,
        width: usize,
        height: usize,
        row_stride: usize,
        data: &[u8],
    ) -> Result<GrayImage, VisionError> {
        let row = check_buffer(layout, width, height, row_stride, data)?;
        let channels = layout.channels();
        let (red, blue) = (layout.red_offset(), layout.blue_offset());
        let mut pixels = Vec::with_capacity(width * height);
        if row > 0 {
            for line in data.chunks(row_stride).take(height) {
                for pixel in line.get(..row).unwrap_or(&[]).chunks_exact(channels) {
                    let at = |i: usize| pixel.get(i).copied().unwrap_or(0);
                    pixels.push(gray_of(at(red), at(1), at(blue)));
                }
            }
        }
        GrayImage::new(width, height, pixels)
    }

    pub fn resize(&self, width: usize, height: usize) -> Result<GrayImage, VisionError> {
        let pixels = resize_area(self.pixels(), self.width(), self.height(), 1, width, height)?;
        GrayImage::new(width, height, pixels)
    }

    pub fn threshold(&self, value: f64) -> GrayImage {
        let limit = cv_floor(value * 255.0);
        let pixels = self
            .pixels()
            .iter()
            .map(|&p| match limit {
                ..0 => 255,
                255.. => 0,
                _ if i32::from(p) > limit => 255,
                _ => 0,
            })
            .collect();
        GrayImage::new(self.width(), self.height(), pixels).unwrap_or_else(|_| self.clone())
    }

    pub fn is_white(&self) -> bool {
        self.pixels().iter().min().is_some_and(|&min| min >= 200)
    }

    pub fn is_black(&self) -> bool {
        self.pixels().iter().max().is_some_and(|&max| max <= 55)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorImage {
    width: usize,
    height: usize,
    bgr: Vec<u8>,
}

impl ColorImage {
    pub fn new(width: usize, height: usize, bgr: Vec<u8>) -> Result<Self, VisionError> {
        if i32::try_from(width).is_err() || i32::try_from(height).is_err() {
            return Err(VisionError::SideTooLarge);
        }
        let expected = width
            .checked_mul(height)
            .and_then(|n| n.checked_mul(3))
            .ok_or(VisionError::SideTooLarge)?;
        if bgr.len() != expected {
            return Err(VisionError::PixelCountMismatch {
                expected,
                actual: bgr.len(),
            });
        }
        Ok(Self { width, height, bgr })
    }

    pub fn from_pixels(
        layout: PixelLayout,
        width: usize,
        height: usize,
        row_stride: usize,
        data: &[u8],
    ) -> Result<Self, VisionError> {
        let row = check_buffer(layout, width, height, row_stride, data)?;
        let channels = layout.channels();
        let (red, blue) = (layout.red_offset(), layout.blue_offset());
        let mut bgr = Vec::with_capacity(width * height * 3);
        if row > 0 {
            for line in data.chunks(row_stride).take(height) {
                for pixel in line.get(..row).unwrap_or(&[]).chunks_exact(channels) {
                    let at = |i: usize| pixel.get(i).copied().unwrap_or(0);
                    bgr.extend_from_slice(&[at(blue), at(1), at(red)]);
                }
            }
        }
        ColorImage::new(width, height, bgr)
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn bgr(&self) -> &[u8] {
        &self.bgr
    }

    pub fn to_gray(&self) -> GrayImage {
        let pixels = self
            .bgr
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[blue, green, red]| gray_of(red, green, blue))
            .collect();
        GrayImage::new(self.width, self.height, pixels).unwrap_or_else(|_| GrayImage::empty())
    }

    pub fn resize(&self, width: usize, height: usize) -> Result<ColorImage, VisionError> {
        let bgr = resize_area(&self.bgr, self.width, self.height, 3, width, height)?;
        ColorImage::new(width, height, bgr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coefficients_sum_to_the_fixed_point_one() {
        assert_eq!(R2Y + G2Y + B2Y, 1 << GRAY_SHIFT);
    }

    #[test]
    fn gray_of_uses_the_opencv_fixed_point_weights_and_rounds_half_up() {
        assert_eq!(gray_of(0, 0, 0), 0);
        assert_eq!(gray_of(255, 255, 255), 255);
        assert_eq!(gray_of(1, 0, 0), 0);
        assert_eq!(gray_of(2, 0, 0), 1);
        assert_eq!(gray_of(0, 1, 0), 1);
        assert_eq!(gray_of(0, 0, 4), 0);
        assert_eq!(gray_of(0, 0, 5), 1);
        assert_eq!(gray_of(255, 0, 0), 76);
        assert_eq!(gray_of(0, 255, 0), 150);
        assert_eq!(gray_of(0, 0, 255), 29);
        assert_eq!(gray_of(10, 200, 30), 124);
        assert_eq!(gray_of(0, 0, 250), 28);
        assert_eq!(gray_of(0, 1, 250), 29);
    }

    #[test]
    fn layouts_read_the_channels_they_name() {
        let pixel = [10_u8, 200, 30, 77];
        let rgba = GrayImage::from_pixels(PixelLayout::Rgba, 1, 1, 4, &pixel).unwrap();
        let bgra = GrayImage::from_pixels(PixelLayout::Bgra, 1, 1, 4, &[30, 200, 10, 77]).unwrap();
        let rgb = GrayImage::from_pixels(PixelLayout::Rgb, 1, 1, 3, &pixel[..3]).unwrap();
        let bgr = GrayImage::from_pixels(PixelLayout::Bgr, 1, 1, 3, &[30, 200, 10]).unwrap();
        for image in [rgba, bgra, rgb, bgr] {
            assert_eq!(image.pixels(), &[gray_of(10, 200, 30)]);
        }
        assert_ne!(gray_of(10, 200, 30), gray_of(30, 200, 10));
    }

    #[test]
    fn alpha_does_not_matter() {
        let a = GrayImage::from_pixels(PixelLayout::Rgba, 1, 1, 4, &[9, 8, 7, 0]).unwrap();
        let b = GrayImage::from_pixels(PixelLayout::Rgba, 1, 1, 4, &[9, 8, 7, 255]).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn row_padding_is_skipped() {
        let data = [1_u8, 2, 3, 4, 99, 99, 5, 6, 7, 8];
        let padded = GrayImage::from_pixels(PixelLayout::Rgba, 1, 2, 6, &data).unwrap();
        let tight =
            GrayImage::from_pixels(PixelLayout::Rgba, 1, 2, 4, &[1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        assert_eq!(padded, tight);
    }

    #[test]
    fn bad_buffers_are_errors() {
        assert_eq!(
            GrayImage::from_pixels(PixelLayout::Rgba, 2, 1, 7, &[0; 8]),
            Err(VisionError::StrideTooSmall)
        );
        assert_eq!(
            GrayImage::from_pixels(PixelLayout::Rgba, 2, 2, 8, &[0; 15]),
            Err(VisionError::PixelCountMismatch {
                expected: 16,
                actual: 15
            })
        );
        assert_eq!(
            GrayImage::from_pixels(PixelLayout::Bgr, 0, 0, 0, &[]).map(|i| i.is_empty()),
            Ok(true)
        );
        assert_eq!(
            GrayImage::from_pixels(PixelLayout::Rgba, usize::MAX, 2, usize::MAX, &[]),
            Err(VisionError::SideTooLarge)
        );
    }

    #[test]
    fn color_image_round_trips_the_channel_order() {
        let image =
            ColorImage::from_pixels(PixelLayout::Rgba, 2, 1, 8, &[1, 2, 3, 255, 4, 5, 6, 0])
                .unwrap();
        assert_eq!(image.bgr(), &[3, 2, 1, 6, 5, 4]);
        let same =
            ColorImage::from_pixels(PixelLayout::Bgra, 2, 1, 8, &[3, 2, 1, 9, 6, 5, 4, 9]).unwrap();
        assert_eq!(image, same);
        assert_eq!(
            image.to_gray().pixels(),
            &[gray_of(1, 2, 3), gray_of(4, 5, 6)]
        );
    }

    #[test]
    fn threshold_is_greater_than_floor_of_value_times_255() {
        let image = GrayImage::new(5, 1, vec![0, 127, 128, 254, 255]).unwrap();
        assert_eq!(image.threshold(0.5).pixels(), &[0, 0, 255, 255, 255]);
        assert_eq!(image.threshold(0.0).pixels(), &[0, 255, 255, 255, 255]);
        assert_eq!(image.threshold(1.0).pixels(), &[0, 0, 0, 0, 0]);
        assert_eq!(image.threshold(-0.1).pixels(), &[255; 5]);
        assert_eq!(image.threshold(2.0).pixels(), &[0; 5]);
        let edge = GrayImage::new(3, 1, vec![152, 153, 154]).unwrap();
        assert_eq!(edge.threshold(0.6).pixels(), &[0, 0, 255]);
        let half = GrayImage::new(3, 1, vec![177, 178, 179]).unwrap();
        assert_eq!(half.threshold(0.7).pixels(), &[0, 0, 255]);
    }

    #[test]
    fn white_and_black_have_closed_bounds() {
        let at = |v: u8| GrayImage::new(2, 1, vec![v, 255]).unwrap();
        assert!(at(200).is_white());
        assert!(!at(199).is_white());
        let low = |v: u8| GrayImage::new(2, 1, vec![0, v]).unwrap();
        assert!(low(55).is_black());
        assert!(!low(56).is_black());
        let empty = GrayImage::empty();
        assert!(!empty.is_white() && !empty.is_black());
    }
}
