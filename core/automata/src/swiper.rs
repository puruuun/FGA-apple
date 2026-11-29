use crate::automata_error::AutomataResult;
use crate::gesture_service::GestureService;
use crate::location::Location;
use crate::platform_impl::PlatformImpl;
use crate::transformer::Transformer;

pub trait Swiper {
    fn invoke(&self, start: Location, end: Location) -> AutomataResult<()>;

    fn scroll(&self, start: Location, end: Location) -> AutomataResult<()>;
}

pub struct RealSwiper<'a, P> {
    gesture_service: &'a dyn GestureService,
    platform_impl: &'a dyn PlatformImpl<P>,
    transform: &'a dyn Transformer,
}

impl<'a, P> RealSwiper<'a, P> {
    pub fn new(
        gesture_service: &'a dyn GestureService,
        platform_impl: &'a dyn PlatformImpl<P>,
        transform: &'a dyn Transformer,
    ) -> Self {
        Self {
            gesture_service,
            platform_impl,
            transform,
        }
    }
}

fn lerp(start: i32, end: i32, fraction: f64) -> i32 {
    (f64::from(start) + f64::from(end.wrapping_sub(start)) * fraction) as i32
}

impl<P> Swiper for RealSwiper<'_, P> {
    fn scroll(&self, start: Location, end: Location) -> AutomataResult<()> {
        let start = self.transform.to_screen_location(start)?;
        let end = self.transform.to_screen_location(end)?;
        self.gesture_service.scroll(start, end)
    }

    fn invoke(&self, start: Location, end: Location) -> AutomataResult<()> {
        let swipe_multiplier = self.platform_impl.prefs().swipe_multiplier();
        let end_x = lerp(start.x, end.x, swipe_multiplier).max(0);

        let end_y = lerp(start.y, end.y, swipe_multiplier).max(0);

        let start = self.transform.to_screen_location(start)?;
        let end = self
            .transform
            .to_screen_location(Location::new(end_x, end_y))?;
        self.gesture_service.swipe(start, end)
    }
}
