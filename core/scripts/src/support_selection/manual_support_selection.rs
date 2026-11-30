use super::support_selection_provider::SupportSelectionProvider;
use super::support_selection_result::SupportSelectionResult;
use crate::entrypoints::auto_battle::ExitReason;
use crate::script_error::ScriptResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ManualSupportSelection;

impl SupportSelectionProvider for ManualSupportSelection {
    fn select(&mut self) -> ScriptResult<SupportSelectionResult> {
        Err(ExitReason::SupportSelectionManual.into())
    }
}
