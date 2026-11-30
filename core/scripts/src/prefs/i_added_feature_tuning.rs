use std::time::Duration;

use automata::AutomataResult;
use automata::kotlin_duration::times;

const DEFAULT_DELAY_PERCENT: i32 = 100;
const QUEST_TAP_SETTLE_MS: (i32, i32) = (50, 1000);
const QUEST_POLL_INTERVAL_MS: (i32, i32) = (100, 2000);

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuestTuning {
    pub quest: FeatureTuning,
    pub tap_settle: Duration,
    pub poll_interval: Duration,
}

fn clamped_millis(value: i32, (lo, hi): (i32, i32)) -> Duration {
    Duration::from_millis(u64::try_from(value.clamp(lo, hi)).unwrap_or(0))
}

impl QuestTuning {
    pub fn new(
        delay_percent: i32,
        similarity_offset_percent: i32,
        tap_settle_ms: i32,
        poll_interval_ms: i32,
    ) -> Self {
        Self {
            quest: FeatureTuning {
                delay_percent,
                similarity_offset_percent,
            },
            tap_settle: clamped_millis(tap_settle_ms, QUEST_TAP_SETTLE_MS),
            poll_interval: clamped_millis(poll_interval_ms, QUEST_POLL_INTERVAL_MS),
        }
    }
}

impl Default for QuestTuning {
    fn default() -> Self {
        Self::new(100, 0, 100, 300)
    }
}
