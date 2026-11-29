use std::time::Duration;

use crate::automata_error::AutomataResult;
use crate::highlight_color::HighlightColor;
use crate::platform_prefs::PlatformPrefs;
use crate::region::Region;

pub trait PlatformImpl<P> {
    fn window_region(&self) -> Region;

    fn can_long_swipe(&self) -> bool;

    fn prefs(&self) -> &dyn PlatformPrefs;

    fn get_resizable_blank_pattern(&self) -> AutomataResult<P>;

    fn highlight(
        &mut self,
        region: Region,
        duration: Duration,
        color: HighlightColor,
    ) -> AutomataResult<()>;
}
