use std::io::Write;

use vision::{CvPattern, GrayImage, VisionError};

use crate::automata_error::{AutomataError, AutomataResult};
use crate::kotlin_math::kotlin_double_to_string;
use crate::r#match::Match;
use crate::pattern::{ImageFeatureMatch, Matches, MeanColor, Pattern};
use crate::region::Region;
use crate::size::Size;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisionPattern {
    pattern: CvPattern,
    tag: String,
}

impl VisionPattern {
    pub fn new(pattern: CvPattern, tag: &str) -> Self {
        Self {
            pattern,
            tag: tag.to_owned(),
        }
    }

    pub fn blank() -> AutomataResult<Self> {
        Ok(Self::new(
            CvPattern::new(GrayImage::new(0, 0, Vec::new())?),
            "",
        ))
    }

    pub fn pattern(&self) -> &CvPattern {
        &self.pattern
    }

    fn resized(&self, size: Size) -> AutomataResult<CvPattern> {
        let side =
            |value: i32| usize::try_from(value).map_err(|_| AutomataError::InvalidArgument("size"));
        Ok(CvPattern::new(
            self.pattern
                .image()
                .resize(side(size.width())?, side(size.height())?)?,
        ))
    }

    fn unmasked(&self) -> AutomataResult<()> {
        if self.pattern.mask().is_some() {
            return Err(VisionError::MaskedNotSupported.into());
        }
        Ok(())
    }
}

fn side(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

impl Pattern for VisionPattern {
    fn width(&self) -> i32 {
        side(self.pattern.width())
    }

    fn height(&self) -> i32 {
        side(self.pattern.height())
    }

    fn tag(&self) -> &str {
        &self.tag
    }

    fn set_tag(&mut self, tag: &str) {
        tag.clone_into(&mut self.tag);
    }

    fn resize(&self, size: Size) -> AutomataResult<Self> {
        self.unmasked()?;
        Ok(Self::new(self.resized(size)?, &self.tag))
    }

    fn resize_into(&self, target: &mut Self, size: Size) -> AutomataResult<()> {
        self.unmasked()?;
        target.unmasked()?;
        target.pattern = self.resized(size)?;
        target.set_tag(&self.tag);
        Ok(())
    }

    fn find_matches<'a>(
        &'a self,
        template: &'a Self,
        similarity: f64,
    ) -> AutomataResult<Matches<'a>> {
        let matches = self.pattern.find_matches(&template.pattern, similarity)?;
        Ok(Box::new(matches.map(|found| {
            Ok(Match::new(
                Region::new(found.x, found.y, found.width, found.height)?,
                found.score,
            ))
        })))
    }

    fn crop(&self, region: Region) -> AutomataResult<Self> {
        let cropped = self
            .pattern
            .crop(region.x(), region.y(), region.width(), region.height())?;
        Ok(Self::new(cropped, &self.tag))
    }

    fn save(&self, _stream: &mut dyn Write) -> AutomataResult<()> {
        Err(AutomataError::NotAvailable("save"))
    }

    fn copy(&self) -> AutomataResult<Self> {
        self.unmasked()?;
        Ok(self.clone())
    }

    fn stacked_with(&self, _other: &Self) -> AutomataResult<Self> {
        Err(AutomataError::NotAvailable("stackedWith"))
    }

    fn threshold(&self, value: f64) -> AutomataResult<Self> {
        self.unmasked()?;
        Ok(Self::new(
            CvPattern::new(self.pattern.image().threshold(value)),
            &format!("{}[threshold={}]", self.tag, kotlin_double_to_string(value)),
        ))
    }

    fn feature_matches(
        &self,
        _scene: &Self,
        _scene_region: Region,
    ) -> AutomataResult<Vec<ImageFeatureMatch>> {
        Err(AutomataError::NotAvailable("featureMatches"))
    }

    fn is_white(&self) -> AutomataResult<bool> {
        Ok(self.pattern.image().is_white())
    }

    fn is_black(&self) -> AutomataResult<bool> {
        let image = self.pattern.image();
        Ok(image.is_empty() || image.is_black())
    }

    fn flood_fill(
        &mut self,
        _x: f64,
        _y: f64,
        _max_diff: f64,
        _new_value: f64,
    ) -> AutomataResult<&mut Self> {
        Err(AutomataError::NotAvailable("floodFill"))
    }

    fn fill_text(&self) -> AutomataResult<Self> {
        Err(AutomataError::NotAvailable("fillText"))
    }

    fn mean_color(&self) -> AutomataResult<Option<MeanColor>> {
        Ok(None)
    }

    fn gray_pixels(&self) -> AutomataResult<Option<Vec<u8>>> {
        let image = self.pattern.image();
        if image.is_empty() {
            return Ok(None);
        }
        Ok(Some(image.pixels().to_vec()))
    }

    fn rgb_pixels(&self) -> AutomataResult<Option<Vec<u8>>> {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(seed: u32, width: usize, height: usize) -> GrayImage {
        let mut state = seed;
        let pixels = (0..width * height)
            .map(|_| {
                state = state.wrapping_mul(1103515245).wrapping_add(12345) & 0x7fff_ffff;
                (state >> 16) as u8
            })
            .collect();
        GrayImage::new(width, height, pixels).unwrap()
    }

    fn pattern(image: GrayImage, tag: &str) -> VisionPattern {
        VisionPattern::new(CvPattern::new(image), tag)
    }

    #[test]
    fn crop_keeps_the_tag_and_clips_to_the_image() {
        let image = pattern(noise(1, 40, 30), "frame");
        let cropped = image.crop(Region::new(30, 20, 50, 50).unwrap()).unwrap();
        assert_eq!((cropped.width(), cropped.height()), (10, 10));
        assert_eq!(cropped.tag(), "frame");
        let expected = image.pattern.image().crop(30, 20, 50, 50).unwrap();
        assert_eq!(
            cropped.gray_pixels().unwrap(),
            Some(expected.pixels().to_vec())
        );
    }

    #[test]
    fn find_matches_returns_regions_of_the_template_size() {
        let image = pattern(noise(7, 60, 40), "frame");
        let template = image.crop(Region::new(20, 10, 12, 9).unwrap()).unwrap();
        let found: Vec<Match> = image
            .find_matches(&template, 0.99)
            .unwrap()
            .collect::<AutomataResult<_>>()
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].region, Region::new(20, 10, 12, 9).unwrap());
        assert!(found[0].score > 0.99);
    }

    #[test]
    fn a_larger_template_finds_nothing() {
        let image = pattern(noise(7, 10, 10), "frame");
        let template = pattern(noise(3, 11, 2), "wide");
        assert_eq!(image.find_matches(&template, 0.0).unwrap().count(), 0);
    }

    #[test]
    fn copy_is_refused_for_a_masked_pattern() {
        let masked = VisionPattern::new(
            CvPattern::with_mask(noise(1, 4, 4), noise(2, 4, 4)).unwrap(),
            "masked",
        );
        assert_eq!(
            masked.copy(),
            Err(AutomataError::Vision(VisionError::MaskedNotSupported))
        );
        let plain = pattern(noise(1, 4, 4), "plain");
        assert_eq!(plain.copy().unwrap(), plain);
    }

    #[test]
    fn masked_patterns_refuse_resize_and_threshold() {
        let masked = VisionPattern::new(
            CvPattern::with_mask(noise(1, 4, 4), noise(2, 4, 4)).unwrap(),
            "masked",
        );
        let mut plain = pattern(noise(1, 4, 4), "plain");
        let size = Size::new(2, 2).unwrap();
        let refused = Err(AutomataError::Vision(VisionError::MaskedNotSupported));
        assert_eq!(masked.resize(size), refused);
        assert_eq!(masked.threshold(0.5), refused);
        assert_eq!(
            masked.resize_into(&mut plain, size),
            Err(AutomataError::Vision(VisionError::MaskedNotSupported))
        );
        let mut masked_target = masked.clone();
        assert_eq!(
            plain.resize_into(&mut masked_target, size),
            Err(AutomataError::Vision(VisionError::MaskedNotSupported))
        );
        assert_eq!(plain.tag(), "plain");
        assert!(plain.resize(size).is_ok());
    }

    #[test]
    fn operations_vision_lacks_say_so() {
        let mut image = pattern(noise(1, 4, 4), "frame");
        assert_eq!(
            image.fill_text(),
            Err(AutomataError::NotAvailable("fillText"))
        );
        assert!(image.flood_fill(0.0, 0.0, 0.0, 0.0).is_err());
        assert_eq!(image.mean_color(), Ok(None));
        assert_eq!(image.rgb_pixels(), Ok(None));
        assert_eq!(VisionPattern::blank().unwrap().gray_pixels(), Ok(None));
    }
}
