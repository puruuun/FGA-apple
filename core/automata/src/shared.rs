use std::cell::{Ref, RefCell, RefMut};

use crate::automata_error::{AutomataError, AutomataResult};

pub type Shared<'a, T> = &'a RefCell<T>;

pub(crate) fn borrow<'b, T: ?Sized>(
    cell: &'b RefCell<T>,
    what: &'static str,
) -> AutomataResult<Ref<'b, T>> {
    cell.try_borrow().map_err(|_| AutomataError::Busy(what))
}

pub(crate) fn borrow_mut<'b, T: ?Sized>(
    cell: &'b RefCell<T>,
    what: &'static str,
) -> AutomataResult<RefMut<'b, T>> {
    cell.try_borrow_mut().map_err(|_| AutomataError::Busy(what))
}
