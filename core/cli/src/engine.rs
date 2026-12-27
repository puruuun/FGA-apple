use crate::{
    images::{self, Assets},
    port::{Gesture, Port, Screen},
};
use automata::{
    AutomataError, AutomataResult, Clock, ColorManager, ExitManager, GameAreaManager,
    GestureService, HighlightColor, Location, OcrService, OcrText, PlatformImpl, PlatformPrefs,
    RealClicker, RealHighlighter, RealImageMatcher, RealScale, RealSwiper, RealTransformer,
    RealWaiter, Region, Scale, Screenshot, ScreenshotManager, ScreenshotService, Size,
    StandardAutomataApi, TextLineOcrOptions, VisionPattern,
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
        images::frame(&bytes, self.size, self.target)
            .map(Screenshot::Owned)
            .map_err(|failure| self.port.frame_error(failure))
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
    port_ref.prepare(&|| {
        crate::screen_guard::ScreenGuard::new(
            size,
            platform.target,
            (area.game_area() * scale.screen_to_image().unwrap_or(1.0))?,
            prefs,
            &locations,
            &transform,
            &images,
        )
    })?;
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
    struct Fake {
        gestures: RefCell<Vec<Gesture>>,
        guard: Option<std::cell::OnceCell<crate::screen_guard::ScreenGuard>>,
    }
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
        fn prepare(
            &self,
            make: &dyn Fn() -> AutomataResult<crate::screen_guard::ScreenGuard>,
        ) -> AutomataResult<()> {
            if let Some(guard) = &self.guard {
                assert!(guard.set(make()?).is_ok());
            }
            Ok(())
        }
        fn message(&self, _: &'static str) {}
        fn screenshot_jpeg(&self) -> AutomataResult<Vec<u8>> {
            Ok(vec![1, 2, 3])
        }
        fn gesture(&self, g: Gesture) -> AutomataResult<()> {
            self.gestures.borrow_mut().push(g);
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
            *fake.gestures.borrow(),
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
    fn expired_party_and_result_taps_need_the_right_marker_and_exact_target() {
        use image::{ExtendedColorType, GrayImage, Luma, codecs::jpeg::JpegEncoder, imageops};
        use scripts::{
            enums::game_server_enum::GameServer,
            prefs::{battle_config::BattleConfig, pref_maker::PrefStore, preferences::PrefsCore},
        };
        let path = Path::new(env!("CARGO_MANIFEST_DIR"));
        let assets = path.join("../../fga/app/src/main/assets");
        let templates = path.join("../testdata/synthetic/harness");
        let store = PrefStore::new();
        let config = BattleConfig::from_store("", &store);
        // Physical taps from the Kotlin auto_battle_turn_wait traces.
        for (width, height, plane_width, party, result, icon_x) in [
            (1280, 720, 1280, (1200, 675), (800, 675), 208),
            (2622, 1206, 1565, (2329, 1072), (1579, 1131), 350),
            (2400, 1080, 1600, (2138, 960), (1440, 1013), 368),
        ] {
            let prefs = Preferences::new(
                PrefsCore::from_store(&store),
                GameServer::Kr,
                Default::default(),
            );
            let port = Rc::new(Fake {
                guard: Some(std::cell::OnceCell::new()),
                ..Fake::default()
            });
            let out = run(
                port.clone(),
                &prefs,
                SupportedRun::check(&config, &prefs).unwrap(),
                Screen::checked(width, height).unwrap(),
                &assets,
                path,
            )
            .unwrap();
            assert!(matches!(out.reason, ExitReason::Unexpected(_)));
            let guard = port.guard.as_ref().unwrap().get().unwrap();
            for ((x, y), name, px, py, other) in [
                (
                    party,
                    "En/selected_party.png",
                    i64::from(plane_width / 2),
                    41,
                    result,
                ),
                (result, "Kr/result.png", icon_x, 182, party),
            ] {
                let marker = image::open(templates.join(name)).unwrap().to_luma8();
                let mut area = GrayImage::from_pixel(plane_width, 720, Luma([90]));
                imageops::replace(&mut area, &marker, px, py);
                let frame = imageops::resize(
                    &area,
                    width as u32,
                    height as u32,
                    imageops::FilterType::Nearest,
                );
                let mut jpeg = Vec::new();
                JpegEncoder::new_with_quality(&mut jpeg, 100)
                    .encode(
                        frame.as_raw(),
                        width as u32,
                        height as u32,
                        ExtendedColorType::L8,
                    )
                    .unwrap();
                let tap = |x, y| Gesture::Tap { x, y, times: 1 };
                assert!(guard.confirms(&jpeg, tap(x, y)).unwrap(), "{width} {name}");
                assert!(!guard.confirms(&jpeg, tap(x + 1, y)).unwrap());
                assert!(!guard.confirms(&jpeg, tap(other.0, other.1)).unwrap());
                assert!(
                    !guard
                        .confirms(
                            &jpeg,
                            Gesture::Swipe {
                                x1: x,
                                y1: y,
                                x2: x,
                                y2: y + 1
                            }
                        )
                        .unwrap()
                );
            }
        }
    }

    fn check_burst(np: bool) {
        use image::{GrayImage, Luma, codecs::jpeg::JpegEncoder, imageops};
        use scripts::{
            enums::game_server_enum::{GameServer, Jp},
            prefs::{battle_config::BattleConfig, pref_maker::PrefStore, preferences::PrefsCore},
        };
        let path = Path::new(env!("CARGO_MANIFEST_DIR"));
        let assets = path.join("../../fga/app/src/main/assets");
        let store = PrefStore::new();
        let config = BattleConfig::from_store("", &store);
        // Kotlin battleSafeMiddleOfScreenClick and missionPopupClearClick.
        for (width, height, plane, x, np_y, popup_y) in [
            (1280, 720, 1280, 640, 275, 50),
            (2622, 1206, 1565, 1311, 461, 84),
            (2400, 1080, 1600, 1200, 413, 75),
        ] {
            let y = if np { np_y } else { popup_y };
            let mut gray = GrayImage::from_pixel(plane, 720, Luma([90]));
            let encode = |area: &GrayImage| {
                let frame = imageops::resize(
                    area,
                    width as u32,
                    height as u32,
                    imageops::FilterType::Nearest,
                );
                let mut jpeg = Vec::new();
                JpegEncoder::new_with_quality(&mut jpeg, 100)
                    .encode_image(&frame)
                    .unwrap();
                jpeg
            };
            let mut area = gray.clone();
            let center = i64::from(plane / 2);
            let mut region_only = Vec::new();
            if np {
                imageops::replace(
                    &mut area,
                    &GrayImage::from_pixel(404, 204, Luma([255])),
                    center - 202,
                    248,
                );
                region_only = encode(&area);
                let menu =
                    image::open(path.join("../testdata/synthetic/harness/Jp/battle_menu.png"))
                        .unwrap()
                        .to_luma8();
                imageops::replace(&mut area, &menu, i64::from(plane) - 120, 189);
                imageops::replace(&mut gray, &menu, i64::from(plane) - 120, 189);
            } else {
                let name = if width == 1280 {
                    "Jp/repeat.png"
                } else {
                    "En/repeat.png"
                };
                let marker = image::open(path.join("../testdata/synthetic/harness").join(name))
                    .unwrap()
                    .to_luma8();
                imageops::replace(&mut area, &marker, center + 185, 556);
            }
            let jpeg = encode(&area);
            for enabled in [false, true] {
                let mut core = PrefsCore::from_store(&store);
                core.mission_popup_clear = !np && enabled;
                let server = if np && enabled {
                    Jp::BetterFgo
                } else {
                    Jp::Original
                };
                let prefs = Preferences::new(core, GameServer::Jp(server), Default::default());
                let port = Rc::new(Fake {
                    guard: Some(std::cell::OnceCell::new()),
                    ..Fake::default()
                });
                let out = run(
                    port.clone(),
                    &prefs,
                    SupportedRun::check(&config, &prefs).unwrap(),
                    Screen::checked(width, height).unwrap(),
                    &assets,
                    path,
                )
                .unwrap();
                assert!(matches!(out.reason, ExitReason::Unexpected(_)));
                let guard = port.guard.as_ref().unwrap().get().unwrap();
                let tap = |x, times| Gesture::Tap { x, y, times };
                assert_eq!(
                    guard.confirms(&jpeg, tap(x, 10)).unwrap(),
                    enabled,
                    "{width}"
                );
                if enabled {
                    if np {
                        assert!(!guard.confirms(&region_only, tap(x, 10)).unwrap());
                        let white = GrayImage::from_pixel(plane, 720, Luma([255]));
                        assert!(!guard.confirms(&encode(&white), tap(x, 10)).unwrap());
                    }
                    assert!(!guard.confirms(&jpeg, tap(x + 1, 10)).unwrap());
                    assert!(!guard.confirms(&jpeg, tap(x, 9)).unwrap());
                    assert!(!guard.confirms(&encode(&gray), tap(x, 10)).unwrap());
                }
            }
        }
    }

    #[test]
    fn burst_np_requires_better_fgo_white_region_and_battle_menu() {
        check_burst(true);
    }

    #[test]
    fn burst_mission_requires_enabled_repeat_including_jp_english_fallback() {
        check_burst(false);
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
            assert!(port.gestures.borrow().is_empty());
        }
    }
}
