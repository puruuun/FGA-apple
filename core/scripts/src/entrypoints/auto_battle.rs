use std::fmt;

use crate::modules::shuffle_until::ShuffleEndReason;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitReason {
    LimitRuns(i32),
    DirectCardsUnavailable(String),
    SkillCommandParseError(String),
    CardPriorityParseError(String),
    StopAfterThisRun,
    OutOfCommandSpells,
    ShuffleUntilReturnFailed,
    ShuffleUntilUnmet {
        reason: ShuffleEndReason,
        presses: i32,
    },
    UnsupportedSetting(UnsupportedSetting),
    TurnLimitRetreatStreak(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedSetting {
    CardCountStart,
    TurnLimitRetreat,
}

impl UnsupportedSetting {
    pub fn key(self) -> &'static str {
        match self {
            UnsupportedSetting::CardCountStart => "command_start_mode",
            UnsupportedSetting::TurnLimitRetreat => "turn_limit_retreat_turns",
        }
    }
}

impl fmt::Display for UnsupportedSetting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnsupportedSetting::CardCountStart => write!(
                f,
                "the card-count start ({} = CardCount) is not supported; set it to Basic",
                self.key()
            ),
            UnsupportedSetting::TurnLimitRetreat => write!(
                f,
                "the turn-limit retreat (turn_limit_retreat_enabled with {} above 0 on Kr or Jp) is not supported; set the turns to 0 to keep withdrawing on a party wipe",
                self.key()
            ),
        }
    }
}

impl fmt::Display for ExitReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExitReason::LimitRuns(count) => write!(f, "run limit reached after {count} runs"),
            ExitReason::DirectCardsUnavailable(sequence) => {
                write!(f, "direct cards unavailable: {sequence}")
            }
            ExitReason::SkillCommandParseError(message) => {
                write!(f, "skill command parse error: {message}")
            }
            ExitReason::CardPriorityParseError(message) => f.write_str(message),
            ExitReason::StopAfterThisRun => f.write_str("stopped after this run"),
            ExitReason::OutOfCommandSpells => f.write_str("out of command spells"),
            ExitReason::ShuffleUntilReturnFailed => {
                f.write_str("shuffle did not return to the battle screen")
            }
            ExitReason::ShuffleUntilUnmet { reason, presses } => {
                write!(f, "shuffle ended unmet: {reason} after {presses} presses")
            }
            ExitReason::UnsupportedSetting(setting) => setting.fmt(f),
            ExitReason::TurnLimitRetreatStreak(count) => {
                write!(f, "stopped after {count} retreats in a row")
            }
        }
    }
}
