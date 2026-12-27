use std::rc::Rc;

use automata::{AutomataResult, Location, Pattern, Region, Size, Transformer, VisionPattern};
use scripts::{i_image_loader::IImageLoader, images::Images, locations::locations::Locations};

use crate::{images, port::Gesture};

struct Marker {
    tap: Location,
    area: Region,
    template: Rc<VisionPattern>,
}

/// A new frame can only authorize an expired tap if the pending target is
/// tied to a known screen. No other input inherits the new frame's lifetime.
pub struct ScreenGuard {
    screen: Size,
    scaled: Size,
    game: Region,
    threshold: f64,
    result_target: Location,
    markers: Vec<Marker>,
}

impl ScreenGuard {
    pub fn new(
        screen: Size,
        scaled: Size,
        game: Region,
        threshold: f64,
        locations: &Locations<'_>,
        transform: &dyn Transformer,
        loader: &dyn IImageLoader<Pattern = VisionPattern>,
    ) -> AutomataResult<Self> {
        // Match AutoBattle::validate and PartySelection in the same coordinate system.
        let l = locations;
        let mut markers = Vec::new();
        for (tap, area, kind) in [
            (
                l.menu_select_quest_click,
                l.menu_screen_region,
                Images::Menu,
            ),
            (
                l.menu_start_quest_click,
                l.selected_party_region,
                Images::SelectedParty,
            ),
            (l.result_click, l.result_screen_region, Images::Result),
            (l.result_click, l.result_bond_region, Images::Bond),
            (
                l.result_click,
                l.result_master_lvl_up_region,
                Images::MasterLevelUp,
            ),
            (
                l.result_click,
                l.result_master_exp_region,
                Images::MasterExp,
            ),
        ] {
            markers.push(Marker {
                tap: transform.to_screen_location(tap)?,
                area: transform.to_image(area)?,
                template: loader.get(kind, None)?,
            });
        }
        Ok(Self {
            screen,
            scaled,
            game,
            threshold,
            result_target: transform.to_screen_location(l.result_click)?,
            markers,
        })
    }

    pub fn is_result_burst(&self, pending: Gesture) -> bool {
        matches!(pending,Gesture::Tap{x,y,times} if times>1 && Location::new(x,y)==self.result_target)
    }

    pub fn confirms(&self, bytes: &[u8], pending: Gesture) -> AutomataResult<bool> {
        let Gesture::Tap { x, y, .. } = pending else {
            return Ok(false);
        };
        let mut candidates = self
            .markers
            .iter()
            .filter(|m| m.tap == Location::new(x, y))
            .peekable();
        if candidates.peek().is_none() {
            return Ok(false);
        }
        let actual = images::frame(bytes, self.screen, self.scaled)?.crop(self.game)?;
        for marker in candidates {
            let window = actual.crop(marker.area)?;
            if window
                .pattern()
                .exists(marker.template.pattern(), self.threshold)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
