use crate::automata_error::AutomataResult;
use crate::location::Location;

pub trait GestureService {
    fn swipe(&self, start: Location, end: Location) -> AutomataResult<()>;

    fn scroll(&self, start: Location, end: Location) -> AutomataResult<()>;

    fn click(&self, location: Location, times: i32) -> AutomataResult<()>;
}
