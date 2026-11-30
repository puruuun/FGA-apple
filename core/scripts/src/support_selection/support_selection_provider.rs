use super::support_selection_result::SupportSelectionResult;
use crate::script_error::ScriptResult;

pub trait SupportSelectionProvider {
    fn select(&mut self) -> ScriptResult<SupportSelectionResult>;
}
