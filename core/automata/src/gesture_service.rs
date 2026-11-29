use crate::automata_error::AutomataResult;
use crate::location::Location;

pub trait GestureService {
    fn swipe(&mut self, start: Location, end: Location) -> AutomataResult<()>;

    fn scroll(&mut self, start: Location, end: Location) -> AutomataResult<()>;

    fn click(&mut self, location: Location, times: i32) -> AutomataResult<()>;
}
