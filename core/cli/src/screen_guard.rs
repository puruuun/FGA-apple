use std::rc::Rc;

use automata::{
    AutomataError, AutomataResult, Location, Pattern, Region, Size, Transformer, VisionPattern,
};
use scripts::{
    enums::game_server_enum::{GameServer, GameServers},
    i_image_loader::IImageLoader,
    images::Images,
    locations::locations::Locations,
    prefs::i_preferences::IPreferences,
};

use crate::{images, port::Gesture};

enum Purpose {
    Single,
    Result,
    MissionPopup,
    NpSkip(Region),
}

impl Purpose {
    // AutoBattle::act, AutoBattle::result and MissionPopupClear::clear.
    fn accepts(&self, times: i32) -> bool {
        match self {
            Self::Single => times == 1,
            Self::Result => matches!(times, 1 | 15),
            Self::MissionPopup | Self::NpSkip(_) => times == 10,
        }
    }
}

struct Marker {
    tap: Location,
    area: Region,
    template: Rc<VisionPattern>,
    purpose: Purpose,
}

/// Only a new, matching screen can authorize another tap in a burst or an
/// expired decision. No other input inherits that frame's lifetime.
pub struct ScreenGuard {
    screen: Size,
    scaled: Size,
    game: Region,
    threshold: f64,
    markers: Vec<Marker>,
}

impl ScreenGuard {
    pub fn new(
        screen: Size,
        scaled: Size,
        game: Region,
        prefs: &dyn IPreferences,
        l: &Locations<'_>,
        transform: &dyn Transformer,
        loader: &dyn IImageLoader<Pattern = VisionPattern>,
    ) -> AutomataResult<Self> {
        let mut markers = Vec::new();
        let mut add = |tap, area, kind, server, purpose| -> AutomataResult<()> {
            markers.push(Marker {
                tap: transform.to_screen_location(tap)?,
                area: transform.to_image(area)?,
                template: loader.get(kind, server)?,
                purpose,
            });
            Ok(())
        };

        add(
            l.menu_select_quest_click,
            l.menu_screen_region,
            Images::Menu,
            None,
            Purpose::Single,
        )?;
        add(
            l.menu_start_quest_click,
            l.selected_party_region,
            Images::SelectedParty,
            None,
            Purpose::Single,
        )?;
        for (area, image) in [
            (l.result_screen_region, Images::Result),
            (l.result_bond_region, Images::Bond),
            (l.result_master_lvl_up_region, Images::MasterLevelUp),
            (l.result_master_exp_region, Images::MasterExp),
        ] {
            add(l.result_click, area, image, None, Purpose::Result)?;
        }

        if prefs.mission_popup_clear() {
            // AutoBattle::find_repeat_button also tries the English image on JP.
            let mut repeat = |server| {
                add(
                    l.mission_popup_clear_click,
                    l.continue_region,
                    Images::Repeat,
                    server,
                    Purpose::MissionPopup,
                )
            };
            repeat(None)?;
            if matches!(prefs.game_server(), GameServer::Jp(_)) {
                repeat(Some(GameServers::DEFAULT))?;
            }
        }
        if prefs.game_server().better_fgo() {
            // A white panel alone is not proof that the game is in the foreground.
            let menu = l
                .battle
                .master
                .battle_menu_search_region()
                .map_err(|_| AutomataError::InvalidArgument("battle menu search region"))?;
            add(
                l.battle.battle_safe_middle_of_screen_click,
                menu,
                Images::BattleMenu,
                None,
                Purpose::NpSkip(transform.to_image(l.np_started_region)?),
            )?;
        }
        Ok(Self {
            screen,
            scaled,
            game,
            threshold: prefs.platform_prefs().min_similarity(),
            markers,
        })
    }

    pub fn confirms(&self, bytes: &[u8], pending: Gesture) -> AutomataResult<bool> {
        let Gesture::Tap { x, y, times } = pending else {
            return Ok(false);
        };
        let mut candidates = self
            .markers
            .iter()
            .filter(|m| m.tap == Location::new(x, y) && m.purpose.accepts(times))
            .peekable();
        if candidates.peek().is_none() {
            return Ok(false);
        }
        let actual = images::frame(bytes, self.screen, self.scaled)?.crop(self.game)?;
        for marker in candidates {
            if let Purpose::NpSkip(region) = marker.purpose
                && !actual.crop(region)?.is_white()?
            {
                continue;
            }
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
