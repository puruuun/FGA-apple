use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScriptAbortException;

impl fmt::Display for ScriptAbortException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the user requested the script to stop")
    }
}

impl std::error::Error for ScriptAbortException {}
