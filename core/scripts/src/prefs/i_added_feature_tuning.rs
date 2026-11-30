#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FeatureTuning {
    pub similarity_offset_percent: i32,
}

impl FeatureTuning {
    pub fn similarity(&self, base: f64) -> f64 {
        (base + f64::from(self.similarity_offset_percent.clamp(-5, 5)) / 100.0).clamp(0.40, 0.99)
    }

    pub fn default_similarity(&self, base: impl FnOnce() -> f64) -> Option<f64> {
        if self.similarity_offset_percent == 0 {
            None
        } else {
            Some(self.similarity(base()))
        }
    }
}
