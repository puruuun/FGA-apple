#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportSelectionResult {
    Refresh,
    ScrollDown,
    EarlyRefresh,
    Done,
}
