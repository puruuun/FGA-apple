use std::cell::Cell;

#[derive(Debug, Default)]
pub struct ColorManager {
    is_color: Cell<bool>,
}

impl ColorManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_color(&self) -> bool {
        self.is_color.get()
    }

    pub fn use_color<T, E>(&self, block: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        self.is_color.set(true);

        let result = block();
        self.is_color.set(false);
        result
    }
}
