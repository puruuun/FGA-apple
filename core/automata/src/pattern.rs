use std::io::Write;

use crate::automata_error::{AutomataError, AutomataResult};
use crate::r#match::Match;
use crate::region::Region;
use crate::size::Size;

pub type Matches<'a> = Box<dyn Iterator<Item = AutomataResult<Match>> + 'a>;

pub trait Pattern: Sized {
    fn width(&self) -> i32;

    fn height(&self) -> i32;

    fn tag(&self) -> &str;

    fn set_tag(&mut self, tag: &str);

    fn resize(&self, size: Size) -> AutomataResult<Self>;

    fn resize_into(&self, target: &mut Self, size: Size) -> AutomataResult<()>;

    fn find_matches<'a>(
        &'a self,
        template: &'a Self,
        similarity: f64,
    ) -> AutomataResult<Matches<'a>>;

    fn crop(&self, region: Region) -> AutomataResult<Self>;

    fn save(&self, stream: &mut dyn Write) -> AutomataResult<()>;

    fn copy(&self) -> AutomataResult<Self>;

    fn stacked_with(&self, _other: &Self) -> AutomataResult<Self> {
        Err(AutomataError::Unsupported("stackedWith"))
    }

    fn threshold(&self, value: f64) -> AutomataResult<Self>;

    fn feature_matches(
        &self,
        _scene: &Self,
        _scene_region: Region,
    ) -> AutomataResult<Vec<ImageFeatureMatch>> {
        Ok(Vec::new())
    }

    fn is_white(&self) -> AutomataResult<bool>;

    fn is_black(&self) -> AutomataResult<bool>;

    fn flood_fill(
        &mut self,
        x: f64,
        y: f64,
        max_diff: f64,
        new_value: f64,
    ) -> AutomataResult<&mut Self>;

    fn fill_text(&self) -> AutomataResult<Self>;

    fn mean_color(&self) -> AutomataResult<Option<MeanColor>>;

    fn gray_pixels(&self) -> AutomataResult<Option<Vec<u8>>>;

    fn rgb_pixels(&self) -> AutomataResult<Option<Vec<u8>>> {
        Ok(None)
    }

    fn size(&self) -> AutomataResult<Size> {
        Ok(Size::new(self.width(), self.height())?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeanColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageFeatureMatch {
    pub map_x: f64,
    pub map_y: f64,
    pub screen_x: f64,
    pub screen_y: f64,
}
