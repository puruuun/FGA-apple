use std::convert::Infallible;

pub type ScriptExitListener<'a, E> = Box<dyn FnMut(E) + 'a>;

pub fn no_listener<'a, E>() -> ScriptExitListener<'a, E> {
    Box::new(|_| {})
}

pub trait EntryPoint<'a> {
    type Error;

    fn script(&mut self) -> Result<Infallible, Self::Error>;

    fn script_exit_listener(&mut self) -> &mut ScriptExitListener<'a, Self::Error>;

    fn paused_status(&self) -> Option<Self::Error> {
        None
    }

    fn run(&mut self) {
        let Err(e) = self.script();
        (self.script_exit_listener())(e);

        *self.script_exit_listener() = no_listener();
    }
}
