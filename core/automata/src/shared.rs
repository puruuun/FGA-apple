use std::cell::{Ref, RefCell, RefMut};

use crate::automata_error::{AutomataError, AutomataResult};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_reports_busy_until_the_writer_is_released() {
        let slot = RefCell::new(42);
        let writer = slot.borrow_mut();
        assert!(matches!(
            borrow(&slot, "sample"),
            Err(AutomataError::Busy("sample"))
        ));
        drop(writer);
        assert_eq!(borrow(&slot, "sample").as_deref(), Ok(&42));
    }
}
