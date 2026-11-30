use std::time::Duration;

use crate::enums::support_class::SupportClass;
use crate::script_error::ScriptResult;

pub trait SupportScreen {
    fn scroll_down(&self) -> ScriptResult<()>;
    fn scroll_to_top(&self) -> ScriptResult<()>;
    fn click(&self, support_class: SupportClass) -> ScriptResult<()>;
    fn delay(&self, duration: Duration) -> ScriptResult<()>;
    fn refresh(&self) -> ScriptResult<()>;
    fn refresh_available(&self) -> ScriptResult<bool>;
    fn is_any_dialog_open(&self) -> ScriptResult<bool>;
    fn no_supports_present(&self) -> ScriptResult<bool>;
    fn some_supports_present(&self) -> ScriptResult<bool>;
    fn is_list_loaded(&self) -> ScriptResult<bool>;
}
