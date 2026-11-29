pub trait PlatformPrefs {
    fn debug_mode(&self) -> bool;

    fn min_similarity(&self) -> f64;

    fn wait_multiplier(&self) -> f64;

    fn swipe_multiplier(&self) -> f64;
}
