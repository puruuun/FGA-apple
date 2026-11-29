use std::cell::{Cell, Ref, RefCell};

use crate::automata_error::{AutomataError, AutomataResult};
use crate::game_area_manager::GameAreaManager;
use crate::pattern::Pattern;
use crate::scale::Scale;
use crate::screenshot_service::ScreenshotService;
use crate::shared::{Shared, borrow, borrow_mut};

pub struct ScreenshotManager<'a, P> {
    game_area_manager: &'a dyn GameAreaManager,
    screenshot_service: Shared<'a, dyn ScreenshotService<P> + 'a>,
    scale: &'a dyn Scale,
    use_previous_snap: Cell<bool>,
    previous_pattern: RefCell<Option<P>>,
}

impl<'a, P: Pattern> ScreenshotManager<'a, P> {
    pub fn new(
        game_area_manager: &'a dyn GameAreaManager,
        screenshot_service: Shared<'a, dyn ScreenshotService<P> + 'a>,
        scale: &'a dyn Scale,
    ) -> Self {
        Self {
            game_area_manager,
            screenshot_service,
            scale,
            use_previous_snap: Cell::new(false),
            previous_pattern: RefCell::new(None),
        }
    }

    pub fn use_previous_snap(&self) -> bool {
        self.use_previous_snap.get()
    }

    pub fn set_use_previous_snap(&self, value: bool) {
        self.use_previous_snap.set(value);
    }

    fn get_scaled_screenshot(&self) -> AutomataResult<P> {
        let mut service = borrow_mut(self.screenshot_service, "screenshot service")?;
        let screenshot = service.take_screenshot()?;
        let game_area =
            (self.game_area_manager.game_area() * self.scale.screen_to_image().unwrap_or(1.0))?;
        screenshot.crop(game_area)
    }

    pub fn snapshot(&self) -> AutomataResult<()> {
        self.keep_as_previous(self.get_scaled_screenshot()?)?;
        self.use_previous_snap.set(true);
        Ok(())
    }

    fn keep_as_previous(&self, pattern: P) -> AutomataResult<()> {
        *borrow_mut(&self.previous_pattern, "previous screenshot")? = Some(pattern);
        Ok(())
    }

    fn previous(&self) -> AutomataResult<Ref<'_, P>> {
        Ref::filter_map(
            borrow(&self.previous_pattern, "previous screenshot")?,
            Option::as_ref,
        )
        .map_err(|_| AutomataError::Busy("previous screenshot"))
    }

    pub fn get_screenshot(&self) -> AutomataResult<Ref<'_, P>> {
        if self.use_previous_snap.get()
            && borrow(&self.previous_pattern, "previous screenshot")?.is_some()
        {
            return self.previous();
        }

        self.keep_as_previous(self.get_scaled_screenshot()?)?;
        self.previous()
    }

    pub fn use_same_snap_in<T, E: From<AutomataError>>(
        &self,
        action: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.snapshot()?;

        let result = action();
        self.use_previous_snap.set(false);
        result
    }
}
