use std::fmt;

use automata::{AutomataError, GeometryError};

use crate::entrypoints::auto_battle::ExitReason;
use crate::locations::location_error::LocationError;
use crate::models::model_error::ModelError;

#[derive(Debug, Clone, PartialEq)]
pub enum ScriptError {
    Automata(AutomataError),
    BattleExit(ExitReason),
    Location(LocationError),
    Model(ModelError),
}

pub type ScriptResult<T> = Result<T, ScriptError>;

impl ScriptError {
    pub fn is_script_abort(&self) -> bool {
        matches!(self, ScriptError::Automata(error) if error.is_script_abort())
    }

    pub fn exit_reason(&self) -> Option<&ExitReason> {
        match self {
            ScriptError::BattleExit(reason) => Some(reason),
            _ => None,
        }
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScriptError::Automata(error) => error.fmt(f),
            ScriptError::BattleExit(reason) => reason.fmt(f),
            ScriptError::Location(error) => error.fmt(f),
            ScriptError::Model(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ScriptError {}

impl From<AutomataError> for ScriptError {
    fn from(error: AutomataError) -> Self {
        ScriptError::Automata(error)
    }
}

impl From<GeometryError> for ScriptError {
    fn from(error: GeometryError) -> Self {
        ScriptError::Automata(AutomataError::Geometry(error))
    }
}

impl From<ExitReason> for ScriptError {
    fn from(reason: ExitReason) -> Self {
        ScriptError::BattleExit(reason)
    }
}

impl From<LocationError> for ScriptError {
    fn from(error: LocationError) -> Self {
        match error {
            LocationError::Automata(error) => ScriptError::Automata(error),
            other => ScriptError::Location(other),
        }
    }
}

impl From<ModelError> for ScriptError {
    fn from(error: ModelError) -> Self {
        match error {
            ModelError::SkillCommandParse(message) => {
                ScriptError::BattleExit(ExitReason::SkillCommandParseError(message))
            }
            ModelError::CardPriorityParse(message) => {
                ScriptError::BattleExit(ExitReason::CardPriorityParseError(message))
            }
            other => ScriptError::Model(other),
        }
    }
}
