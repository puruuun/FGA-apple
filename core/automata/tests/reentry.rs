#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::cell::{Cell, OnceCell, RefCell};
use std::time::Duration;

use automata::{
    AutomataError, AutomataResult, ColorManager, CompareBy, ExitManager, GameAreaManager,
    HighlightColor, ImageMatcher, Pattern, PlatformImpl, PlatformPrefs, RealHighlighter,
    RealImageMatcher, RealScale, RealTransformer, RealWaiter, Region, ResizedScreenshotProvider,
    Screenshot, ScreenshotManager, ScreenshotService, VisionPattern,
};
use common::{Config, FakeHost, FakePattern};
use vision::{CvPattern, GrayImage};

struct Frames;

impl ScreenshotService<VisionPattern> for Frames {
    fn take_screenshot(&self) -> AutomataResult<Screenshot<'_, VisionPattern>> {
        let image = GrayImage::new(40, 20, vec![90; 800]).unwrap();
        Ok(Screenshot::Owned(VisionPattern::new(
            CvPattern::new(image),
            "frame",
        )))
    }
}

struct Prefs;

impl PlatformPrefs for Prefs {
    fn debug_mode(&self) -> bool {
        false
    }

    fn min_similarity(&self) -> f64 {
        0.8
    }

    fn wait_multiplier(&self) -> f64 {
        1.0
    }

    fn swipe_multiplier(&self) -> f64 {
        1.0
    }
}

struct Platform;

impl PlatformImpl<VisionPattern> for Platform {
    fn window_region(&self) -> Region {
        Region::new(0, 0, 40, 20).unwrap()
    }

    fn can_long_swipe(&self) -> bool {
        true
    }

    fn prefs(&self) -> &dyn PlatformPrefs {
        &Prefs
    }

    fn get_resizable_blank_pattern(&self) -> AutomataResult<VisionPattern> {
        VisionPattern::blank()
    }

    fn highlight(
        &self,
        _region: Region,
        _duration: Duration,
        _color: HighlightColor,
    ) -> AutomataResult<()> {
        Ok(())
    }
}

struct ProviderArea<'p> {
    provider: &'p ResizedScreenshotProvider<'p, VisionPattern>,
    inner: RefCell<Vec<AutomataResult<()>>>,
}

impl GameAreaManager for ProviderArea<'_> {
    fn script_dimension(&self) -> CompareBy {
        CompareBy::Height(20)
    }

    fn compare_dimension(&self) -> CompareBy {
        CompareBy::Height(10)
    }

    fn game_area(&self) -> Region {
        let taken = self.provider.take_screenshot().map(|_| ());
        self.inner.borrow_mut().push(taken);
        Region::new(0, 0, 40, 20).unwrap()
    }
}

#[test]
fn a_game_area_that_takes_a_screenshot_through_the_held_provider_is_busy() {
    let frames = Frames;
    let provider = ResizedScreenshotProvider::new(&frames, 0.5, &Platform).unwrap();
    let area = ProviderArea {
        provider: &provider,
        inner: RefCell::new(Vec::new()),
    };
    let scale = RealScale::new(&area);
    let manager = ScreenshotManager::new(&area, &provider, &scale);
    let outer = manager
        .get_screenshot()
        .map(|shot| (shot.width(), shot.height()));
    assert_eq!(outer, Ok((20, 10)));
    let inner = area.inner.into_inner();
    assert!(!inner.is_empty());
    assert!(
        inner
            .iter()
            .all(|r| *r == Err(AutomataError::Busy("resize target"))),
        "{inner:?}"
    );
}

struct ManagerArea<'a> {
    manager: OnceCell<&'a ScreenshotManager<'a, FakePattern>>,
    armed: Cell<bool>,
    depth: Cell<u32>,
    inner: RefCell<Vec<AutomataResult<()>>>,
}

impl GameAreaManager for ManagerArea<'_> {
    fn script_dimension(&self) -> CompareBy {
        CompareBy::Height(1440)
    }

    fn compare_dimension(&self) -> CompareBy {
        CompareBy::Height(720)
    }

    fn game_area(&self) -> Region {
        if self.armed.get()
            && self.depth.get() == 0
            && let Some(manager) = self.manager.get()
        {
            self.depth.set(1);
            let taken = manager.get_screenshot().map(|_| ());
            self.inner.borrow_mut().push(taken);
            self.depth.set(0);
        }
        Region::new(40, 0, 1600, 900).unwrap()
    }
}

#[test]
fn a_game_area_that_reads_the_screenshot_manager_while_find_all_crops_is_busy() {
    let color = ColorManager::new();
    let host = FakeHost::new(Config::default(), &color);
    let area = ManagerArea {
        manager: OnceCell::new(),
        armed: Cell::new(false),
        depth: Cell::new(0),
        inner: RefCell::new(Vec::new()),
    };
    let scale = RealScale::new(&area);
    let transform = RealTransformer::new(&area, &scale);
    let exit_manager = ExitManager::new(&host, &host);
    let manager = ScreenshotManager::new(&area, &host, &scale);
    assert!(area.manager.set(&manager).is_ok());
    let highlight = RealHighlighter::new(&exit_manager, &host, &transform);
    let wait = RealWaiter::new(&host, &exit_manager);
    let matcher = RealImageMatcher::new(
        &exit_manager,
        &manager,
        &host,
        &wait,
        &highlight,
        &transform,
        &host,
    );
    let template = FakePattern::template("A", 50, 40);
    area.armed.set(true);
    let found = matcher.find_all(Region::new(500, 300, 400, 200).unwrap(), &template, None);
    area.armed.set(false);
    assert_eq!(found.map(|m| m.len()), Ok(0));
    let inner = area.inner.take();
    assert!(
        inner.contains(&Err(AutomataError::Busy("previous screenshot"))),
        "{inner:?}"
    );
}
