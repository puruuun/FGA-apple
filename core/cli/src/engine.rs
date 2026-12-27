use crate::{
    images::{self, Assets},
    port::{Gesture, Port, Screen},
};
use automata::{
    AutomataError, AutomataResult, Clock, ColorManager, ExitManager, GestureService,
    HighlightColor, Location, OcrService, OcrText, PlatformImpl, PlatformPrefs, RealClicker,
    RealHighlighter, RealImageMatcher, RealScale, RealSwiper, RealTransformer, RealWaiter, Region,
    Scale, Screenshot, ScreenshotManager, ScreenshotService, Size, StandardAutomataApi,
    TextLineOcrOptions, VisionPattern,
};
use scripts::{
    entrypoints::auto_battle::{AutoBattle, AutoBattleExit},
    fgo_automata_api::FgoAutomataApi,
    fgo_game_area_manager::FgoGameAreaManager,
    i_script_messages::{IScriptMessages, ScriptLog, ScriptNotify},
    image_loader::ImageLoader,
    locations::{
        api_battle_menu_finder::ApiBattleMenuFinder,
        attack_screen_locations::AttackScreenLocations,
        battle_screen_locations::BattleScreenLocations,
        bond_locations::BondLocations,
        fp_locations::FPLocations,
        locations::Locations,
        lottery_locations::LotteryLocations,
        master_locations::MasterLocations,
        quest_item_locations::QuestItemLocations,
        script_area_transforms::{ScriptAreaTransforms, Transforms},
        servant_level_locations::ServantLevelLocations,
        support_screen_locations::SupportScreenLocations,
    },
    modules::{
        connection_retry::ConnectionRetry, support_class_picker::SupportClassPicker,
        support_screen::RealSupportScreen, support_screen_refresher::SupportScreenRefresher,
        unsupported_settings::SupportedRun,
    },
    prefs::{i_preferences::IPreferences, preferences::Preferences},
    script_error::ScriptResult,
};
use std::{path::Path, rc::Rc, sync::Arc, time::Duration};

struct Gestures<'a> {
    port: &'a dyn Port,
    size: Size,
}

impl Gestures<'_> {
    fn point(&self, p: Location) -> AutomataResult<(i32, i32)> {
        if !(0..self.size.width()).contains(&p.x) || !(0..self.size.height()).contains(&p.y) {
            return Err(AutomataError::InvalidArgument("gesture outside screen"));
        }
        Ok((p.x, p.y))
    }
}

impl GestureService for Gestures<'_> {
    fn click(&self, at: Location, times: i32) -> AutomataResult<()> {
        let (x, y) = self.point(at)?;
        if times <= 0 {
            return Err(AutomataError::InvalidArgument("tap count"));
        }
        self.port.gesture(Gesture::Tap { x, y, times })
    }
    fn swipe(&self, start: Location, end: Location) -> AutomataResult<()> {
        let (x1, y1) = self.point(start)?;
        let (x2, y2) = self.point(end)?;
        self.port.gesture(Gesture::Swipe { x1, y1, x2, y2 })
    }
    fn scroll(&self, start: Location, end: Location) -> AutomataResult<()> {
        let (x1, y1) = self.point(start)?;
        let (x2, y2) = self.point(end)?;
        self.port.gesture(Gesture::Scroll { x1, y1, x2, y2 })
    }
}

struct Platform<'a> {
    port: &'a dyn Port,
    prefs: &'a Preferences,
    size: Size,
    target: Size,
}
fn frame_size(size: Size, scale: &dyn Scale) -> AutomataResult<Size> {
    Ok((size * scale.screen_to_image().unwrap_or(1.0))?)
}
impl ScreenshotService<VisionPattern> for Platform<'_> {
    fn take_screenshot(&self) -> AutomataResult<Screenshot<'_, VisionPattern>> {
        let bytes = self.port.screenshot_jpeg()?;
        Ok(Screenshot::Owned(images::frame(
            &bytes,
            self.size,
            self.target,
        )?))
    }
}
impl PlatformImpl<VisionPattern> for Platform<'_> {
    fn window_region(&self) -> Region {
        Region::from_location_size(Location::default(), self.size)
    }
    fn can_long_swipe(&self) -> bool {
        true
    }
    fn prefs(&self) -> &dyn PlatformPrefs {
        self.prefs.platform_prefs()
    }
    fn get_resizable_blank_pattern(&self) -> AutomataResult<VisionPattern> {
        VisionPattern::blank()
    }
    fn highlight(&self, _: Region, _: Duration, _: HighlightColor) -> AutomataResult<()> {
        Ok(())
    }
}
impl OcrService<VisionPattern> for Platform<'_> {
    fn detect_text(&self, _: &VisionPattern) -> AutomataResult<String> {
        Err(AutomataError::Unsupported("OCR"))
    }
    fn detect_text_line(
        &self,
        _: &VisionPattern,
        _: &TextLineOcrOptions,
    ) -> AutomataResult<OcrText> {
        Err(AutomataError::Unsupported("OCR"))
    }
}
impl IScriptMessages for Platform<'_> {
    // Payloads can contain settings or template identifiers. Only expose event names.
    fn notify(&self, action: ScriptNotify) {
        self.port.message(match action {
            ScriptNotify::GrandScoreNotSupported => "GrandScoreNotSupported",
            ScriptNotify::SupportListUpdatingIn(_) => "SupportListUpdatingIn",
            ScriptNotify::WaitForAPRegen { .. } => "WaitForAPRegen",
            ScriptNotify::CEDropped => "CEDropped",
            ScriptNotify::CEGet => "CEGet",
            ScriptNotify::BetweenRuns { .. } => "BetweenRuns",
            ScriptNotify::FailedToDetermineCards { .. } => "FailedToDetermineCards",
        });
    }
    fn log(&self, item: ScriptLog) {
        self.port.message(match item {
            ScriptLog::CaptureMode(_) => "CaptureMode",
            ScriptLog::FriendRequest { .. } => "FriendRequest",
            ScriptLog::CurrentParty(_) => "CurrentParty",
            ScriptLog::GrandScoreIgnored { .. } => "GrandScoreIgnored",
            ScriptLog::MaxSkills { .. } => "MaxSkills",
            ScriptLog::ShuffleUntil(_) => "ShuffleUntil",
            ScriptLog::FaceCardCheck(_) => "FaceCardCheck",
            ScriptLog::DefaultMasterOffset => "DefaultMasterOffset",
            ScriptLog::ClickingNPs(_) => "ClickingNPs",
            ScriptLog::DirectCardsFallback { .. } => "DirectCardsFallback",
            ScriptLog::ClickingCards(_) => "ClickingCards",
            ScriptLog::ServantEnteredSlot { .. } => "ServantEnteredSlot",
            ScriptLog::SupportFaceDecision { .. } => "SupportFaceDecision",
            ScriptLog::CardDecision { .. } => "CardDecision",
            ScriptLog::FaceCardReadings { .. } => "FaceCardReadings",
            ScriptLog::CardsBelongToServant { .. } => "CardsBelongToServant",
        });
    }
}

pub fn run(
    port: Rc<dyn Port>,
    prefs: &Preferences,
    run: SupportedRun<'_>,
    screen: Screen,
    assets: &Path,
    data: &Path,
) -> Result<AutoBattleExit, String> {
    Screen::checked(screen.width, screen.height)?;
    if prefs.game_server() != run.supported().game_server() {
        return Err("battle server mismatch".into());
    }
    execute(port, prefs, run, screen, Assets::new(assets, data))
        .map_err(crate::config::initialization_error)
}

fn execute(
    port: Rc<dyn Port>,
    prefs: &Preferences,
    run: SupportedRun<'_>,
    screen: Screen,
    assets: Assets,
) -> ScriptResult<AutoBattleExit> {
    let size = Size::new(screen.width, screen.height)?;
    let area = FgoGameAreaManager::new(size, Location::default)?;
    let scale = RealScale::new(&area);
    let transform = RealTransformer::new(&area, &scale);
    let port_ref = port.as_ref();
    let platform = Platform {
        port: port_ref,
        prefs,
        size,
        target: frame_size(size, &scale)?,
    };
    let gestures = Gestures {
        port: port_ref,
        size,
    };
    let exit = ExitManager::new(port_ref, port_ref);
    let screenshots = ScreenshotManager::new(&area, &platform, &scale);
    let highlight = RealHighlighter::new(&exit, &platform, &transform);
    let wait = RealWaiter::new(&platform, &exit);
    let click = RealClicker::new(&gestures, &exit, &transform);
    let swipe = RealSwiper::new(&gestures, &platform, &transform);
    let matcher = RealImageMatcher::new(
        &exit,
        &screenshots,
        &platform,
        &wait,
        &highlight,
        &transform,
        port_ref,
    );
    let color = Rc::new(ColorManager::new());
    let api = StandardAutomataApi::new(
        &screenshots,
        &highlight,
        &click,
        &matcher,
        &transform,
        &color,
        &wait,
        &platform,
    );
    let server = prefs.game_server();
    let mode = Rc::clone(&color);
    let images = ImageLoader::new(assets, move || server, move || mode.is_color());
    let transforms: Transforms = Arc::new(ScriptAreaTransforms::new(
        &scale,
        &area,
        server,
        platform.can_long_swipe(),
    )?);
    let master = MasterLocations::new(
        transforms.clone(),
        Box::new(ApiBattleMenuFinder::new(&api, &images, &platform)),
    )?;
    let locations = Locations::new(
        transforms.clone(),
        FPLocations::new(transforms.clone())?,
        LotteryLocations::new(transforms.clone())?,
        SupportScreenLocations::new(transforms.clone())?,
        AttackScreenLocations::new(transforms.clone()),
        BattleScreenLocations::new(transforms.clone(), master)?,
        ServantLevelLocations::new(transforms.clone())?,
        QuestItemLocations::new(transforms.clone())?,
        BondLocations::new(transforms)?,
    )?;
    let fgo = FgoAutomataApi::new(&api, prefs, &images, &locations, &platform);
    let support = RealSupportScreen::new(&fgo, &swipe);
    let picker = SupportClassPicker::new(&support, run.supported());
    let clock: Rc<dyn Clock> = port.clone();
    let refresher = SupportScreenRefresher::new(
        &fgo,
        &support,
        ConnectionRetry::new(),
        picker,
        clock.clone(),
    );
    let mut battle = AutoBattle::new(&fgo, run, &support, &refresher, clock)?;
    let Err(exit) = battle.script();
    Ok(exit)
}
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use automata::{ScriptControl, Sleep};
    use scripts::entrypoints::auto_battle::ExitReason;
    use std::cell::RefCell;
    #[derive(Default)]
    struct Fake(RefCell<Vec<Gesture>>);
    impl Clock for Fake {
        fn now(&self) -> Duration {
            Duration::ZERO
        }
        fn sleep(&self, _: Duration) -> AutomataResult<Sleep> {
            Err(AutomataError::Unsupported("unexpected wait"))
        }
    }
    impl ScriptControl for Fake {
        fn is_exit_requested(&self) -> bool {
            false
        }
        fn is_paused(&self) -> bool {
            false
        }
        fn wait_while_paused(&self) -> AutomataResult<()> {
            Ok(())
        }
    }
    impl Port for Fake {
        fn message(&self, _: &'static str) {}
        fn screenshot_jpeg(&self) -> AutomataResult<Vec<u8>> {
            Ok(vec![1, 2, 3])
        }
        fn gesture(&self, g: Gesture) -> AutomataResult<()> {
            self.0.borrow_mut().push(g);
            Ok(())
        }
    }
    #[test]
    fn dispatch_preserves_order_edges_distinct_gestures_and_repeat_count() {
        let fake = Fake::default();
        let gestures = Gestures {
            port: &fake,
            size: Size::new(1280, 720).unwrap(),
        };
        let a = Location::new(0, 0);
        let b = Location::new(1279, 719);
        gestures.click(b, 3).unwrap();
        gestures.swipe(a, b).unwrap();
        gestures.scroll(b, a).unwrap();
        assert!(gestures.click(Location::new(1280, 719), 1).is_err());
        assert!(gestures.click(a, 0).is_err());
        assert!(gestures.swipe(a, Location::new(0, 720)).is_err());
        assert!(gestures.scroll(Location::new(-1, 0), b).is_err());
        assert_eq!(
            *fake.0.borrow(),
            [
                Gesture::Tap {
                    x: 1279,
                    y: 719,
                    times: 3
                },
                Gesture::Swipe {
                    x1: 0,
                    y1: 0,
                    x2: 1279,
                    y2: 719
                },
                Gesture::Scroll {
                    x1: 1279,
                    y1: 719,
                    x2: 0,
                    y2: 0
                }
            ]
        );
    }
    #[test]
    fn scales_full_screen_before_game_area_crop() {
        for (width, height, expected) in [(1280, 720, 1280), (2622, 1206, 1565), (2400, 1080, 1600)]
        {
            let size = Size::new(width, height).unwrap();
            let area = FgoGameAreaManager::new(size, Location::default).unwrap();
            let target = frame_size(size, &RealScale::new(&area)).unwrap();
            assert_eq!(target, Size::new(expected, 720).unwrap());
        }
    }

    #[test]
    fn checked_battle_stops_on_invalid_frame_before_any_gesture() {
        use scripts::{
            enums::game_server_enum::GameServers,
            prefs::{battle_config::BattleConfig, pref_maker::PrefStore, preferences::PrefsCore},
        };
        let store = PrefStore::new();
        let config = BattleConfig::from_store("", &store);
        let port = Rc::new(Fake::default());
        let path = Path::new(env!("CARGO_MANIFEST_DIR"));
        for server in GameServers::VALUES {
            let prefs = Preferences::new(PrefsCore::from_store(&store), server, Default::default());
            let checked = SupportedRun::check(&config, &prefs).unwrap();
            let exit = run(
                port.clone(),
                &prefs,
                checked,
                Screen::checked(1280, 720).unwrap(),
                path,
                path,
            )
            .unwrap();
            assert!(
                matches!(exit.reason,ExitReason::Unexpected(ref message) if message.contains("JPEG")),
                "{:?}",
                exit.reason
            );
            assert_eq!(exit.state.times_refilled, 0);
            assert_eq!(exit.state.times_ran, 0);
            assert!(port.0.borrow().is_empty());
        }
    }
}
