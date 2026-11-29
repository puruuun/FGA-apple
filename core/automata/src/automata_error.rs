use std::fmt;

use vision::VisionError;

use crate::kotlin_math::GeometryError;
use crate::script_abort_exception::ScriptAbortException;

#[derive(Debug, Clone, PartialEq)]
pub enum AutomataError {
    ScriptAbort(ScriptAbortException),
    Geometry(GeometryError),
    Vision(VisionError),
    NotAvailable(&'static str),
    Unsupported(&'static str),
    InvalidArgument(&'static str),
    Busy(&'static str),
    Platform(String),
}

impl AutomataError {
    pub fn is_script_abort(&self) -> bool {
        matches!(self, AutomataError::ScriptAbort(_))
    }
}

impl fmt::Display for AutomataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AutomataError::ScriptAbort(e) => e.fmt(f),
            AutomataError::Geometry(e) => e.fmt(f),
            AutomataError::Vision(e) => e.fmt(f),
            AutomataError::NotAvailable(op) => write!(f, "{op} is not available yet"),
            AutomataError::Unsupported(op) => write!(f, "{op} is not supported"),
            AutomataError::InvalidArgument(what) => write!(f, "invalid argument: {what}"),
            AutomataError::Busy(what) => write!(f, "{what} is already in use"),
            AutomataError::Platform(message) => write!(f, "platform: {message}"),
        }
    }
}

impl std::error::Error for AutomataError {}

impl From<ScriptAbortException> for AutomataError {
    fn from(e: ScriptAbortException) -> Self {
        AutomataError::ScriptAbort(e)
    }
}

impl From<GeometryError> for AutomataError {
    fn from(e: GeometryError) -> Self {
        AutomataError::Geometry(e)
    }
}

impl From<VisionError> for AutomataError {
    fn from(e: VisionError) -> Self {
        AutomataError::Vision(e)
    }
}

pub type AutomataResult<T> = Result<T, AutomataError>;
