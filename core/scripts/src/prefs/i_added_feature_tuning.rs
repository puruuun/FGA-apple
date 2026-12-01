use std::time::Duration;

use automata::AutomataResult;
use automata::kotlin_duration::times;

const DEFAULT_DELAY_PERCENT: i32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureTuning {
    pub delay_percent: i32,
    pub similarity_offset_percent: i32,
}

impl Default for FeatureTuning {
    fn default() -> Self {
        Self {
            delay_percent: DEFAULT_DELAY_PERCENT,
            similarity_offset_percent: 0,
        }
    }
}

impl FeatureTuning {
    pub fn delay(&self, base: Duration) -> AutomataResult<Duration> {
        if self.delay_percent == DEFAULT_DELAY_PERCENT {
            Ok(base)
        } else {
            times(base, f64::from(self.delay_percent.clamp(50, 300)) / 100.0)
        }
    }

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
