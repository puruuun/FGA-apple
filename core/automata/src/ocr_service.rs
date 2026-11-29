use crate::automata_error::{AutomataError, AutomataResult};

pub trait OcrService<P> {
    fn detect_text(&mut self, pattern: &P) -> AutomataResult<String>;

    fn detect_text_line(
        &mut self,
        pattern: &P,
        options: &TextLineOcrOptions,
    ) -> AutomataResult<OcrText>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrText {
    pub text: String,
    pub confidence: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextLineOcrOptions {
    pub scale: i32,
    pub threshold: f64,
    pub fill_outline: bool,
    pub padding: i32,
    pub allowed_characters: String,
    pub invert: bool,
    pub raw_grayscale: bool,
    pub horizontal_scale: f64,
    pub language: String,
}

impl Default for TextLineOcrOptions {
    fn default() -> Self {
        Self {
            scale: 1,
            threshold: 0.5,
            fill_outline: false,
            padding: 0,
            allowed_characters: String::new(),
            invert: false,
            raw_grayscale: false,
            horizontal_scale: 1.0,
            language: "eng".to_owned(),
        }
    }
}

impl TextLineOcrOptions {
    pub fn checked(self) -> AutomataResult<Self> {
        if !["eng", "jpn_weekly", "kor_weekly"].contains(&self.language.as_str()) {
            return Err(AutomataError::InvalidArgument("language"));
        }
        if self.scale <= 0 {
            return Err(AutomataError::InvalidArgument("scale"));
        }
        if !(self.horizontal_scale.is_finite() && self.horizontal_scale > 0.0) {
            return Err(AutomataError::InvalidArgument("horizontalScale"));
        }
        if !(0.0..=1.0).contains(&self.threshold) {
            return Err(AutomataError::InvalidArgument("threshold"));
        }
        if self.padding < 0 {
            return Err(AutomataError::InvalidArgument("padding"));
        }
        if self.raw_grayscale && self.fill_outline {
            return Err(AutomataError::InvalidArgument(
                "rawGrayscale with fillOutline",
            ));
        }
        Ok(self)
    }
}
