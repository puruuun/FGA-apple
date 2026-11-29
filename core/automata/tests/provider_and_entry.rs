#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::cell::{Cell, RefCell};
use std::convert::Infallible;
use std::io::Write;
use std::time::Duration;

use automata::pattern::Matches;
use automata::{
    AutomataError, AutomataResult, EntryPoint, HighlightColor, MeanColor, Pattern, PlatformImpl,
    PlatformPrefs, Region, ResizedScreenshotProvider, Screenshot, ScreenshotService,
    ScriptAbortException, ScriptExitListener, Size,
};
use common::expected;

struct ResizeRecorder<'l> {
    width: i32,
    height: i32,
    tag: String,
    lines: &'l RefCell<Vec<String>>,
}

impl Pattern for ResizeRecorder<'_> {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn tag(&self) -> &str {
        &self.tag
    }

    fn set_tag(&mut self, tag: &str) {
        self.tag = tag.to_owned();
    }

    fn resize(&self, _size: Size) -> AutomataResult<Self> {
        Err(AutomataError::Unsupported("resize"))
    }

    fn resize_into(&self, target: &mut Self, size: Size) -> AutomataResult<()> {
        self.lines.borrow_mut().push(format!(
            "resize {} {}x{} to {}x{} into {}",
            self.tag,
            self.width,
            self.height,
            size.width(),
            size.height(),
            target.tag
        ));
        target.set_tag(&self.tag);
        Ok(())
    }

    fn find_matches<'a>(
        &'a self,
        _template: &'a Self,
        _similarity: f64,
    ) -> AutomataResult<Matches<'a>> {
        Ok(Box::new(std::iter::empty()))
    }

    fn crop(&self, _region: Region) -> AutomataResult<Self> {
        Err(AutomataError::Unsupported("crop"))
    }

    fn save(&self, _stream: &mut dyn Write) -> AutomataResult<()> {
        Err(AutomataError::Unsupported("save"))
    }

    fn copy(&self) -> AutomataResult<Self> {
        self.lines.borrow_mut().push(format!("copy {}", self.tag));
        Ok(Self {
            width: self.width,
            height: self.height,
            tag: format!("{} copy", self.tag),
            lines: self.lines,
        })
    }

    fn threshold(&self, _value: f64) -> AutomataResult<Self> {
        Err(AutomataError::Unsupported("threshold"))
    }

    fn is_white(&self) -> AutomataResult<bool> {
        Ok(false)
    }

    fn is_black(&self) -> AutomataResult<bool> {
        Ok(false)
    }

    fn flood_fill(
        &mut self,
        _x: f64,
        _y: f64,
        _max_diff: f64,
        _new_value: f64,
    ) -> AutomataResult<&mut Self> {
        Ok(self)
    }

    fn fill_text(&self) -> AutomataResult<Self> {
        Err(AutomataError::Unsupported("fillText"))
    }

    fn mean_color(&self) -> AutomataResult<Option<MeanColor>> {
        Ok(None)
    }

    fn gray_pixels(&self) -> AutomataResult<Option<Vec<u8>>> {
        Ok(None)
    }
}

struct Original<'l> {
    shots: Cell<u32>,
    lines: &'l RefCell<Vec<String>>,
}

impl<'l> ScreenshotService<ResizeRecorder<'l>> for Original<'l> {
    fn take_screenshot(&self) -> AutomataResult<Screenshot<'_, ResizeRecorder<'l>>> {
        self.shots.set(self.shots.get() + 1);
        self.lines
            .borrow_mut()
            .push(format!("take {}", self.shots.get()));
        Ok(Screenshot::Owned(ResizeRecorder {
            width: 1683,
            height: 901,
            tag: format!("shot{}", self.shots.get()),
            lines: self.lines,
        }))
    }
}

struct NoPrefs;

impl PlatformPrefs for NoPrefs {
    fn debug_mode(&self) -> bool {
        false
    }

    fn min_similarity(&self) -> f64 {
        0.0
    }

    fn wait_multiplier(&self) -> f64 {
        1.0
    }

    fn swipe_multiplier(&self) -> f64 {
        1.0
    }
}

struct Platform<'l> {
    lines: &'l RefCell<Vec<String>>,
}

impl<'l> PlatformImpl<ResizeRecorder<'l>> for Platform<'l> {
    fn window_region(&self) -> Region {
        Region::new(0, 0, 1683, 901).unwrap()
    }

    fn can_long_swipe(&self) -> bool {
        true
    }

    fn prefs(&self) -> &dyn PlatformPrefs {
        &NoPrefs
    }

    fn get_resizable_blank_pattern(&self) -> AutomataResult<ResizeRecorder<'l>> {
        Ok(ResizeRecorder {
            width: 1,
            height: 1,
            tag: "blank".to_owned(),
            lines: self.lines,
        })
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

#[test]
fn resized_screenshot_provider_matches_kotlin() {
    let lines = RefCell::new(Vec::new());
    let original = Original {
        shots: Cell::new(0),
        lines: &lines,
    };
    let platform = Platform { lines: &lines };
    let provider = ResizedScreenshotProvider::new(&original, 0.8, &platform).unwrap();
    let first = provider.take_screenshot().unwrap();
    let first_line = format!("got {} {}x{}", first.tag, first.width, first.height);
    let first_address = std::ptr::from_ref(&*first);
    drop(first);
    lines.borrow_mut().push(first_line);
    provider.resize(0.5);
    let second = provider.take_screenshot().unwrap();
    let same = std::ptr::eq(first_address, &*second);
    let second_line = format!("got {} same={same}", second.tag);
    drop(second);
    lines.borrow_mut().push(second_line);
    let full = provider.take_full_display_screenshot().unwrap();
    let full_line = format!("full {} {}x{}", full.tag, full.width, full.height);
    lines.borrow_mut().push(full_line);
    drop(full);
    drop(provider);
    assert_eq!(lines.into_inner(), expected("resized_provider"));
}

struct Failing<'a> {
    runs: u32,
    listener: ScriptExitListener<'a, AutomataError>,
}

impl<'a> EntryPoint<'a> for Failing<'a> {
    type Error = AutomataError;

    fn script(&mut self) -> Result<Infallible, AutomataError> {
        self.runs += 1;
        Err(ScriptAbortException.into())
    }

    fn script_exit_listener(&mut self) -> &mut ScriptExitListener<'a, AutomataError> {
        &mut self.listener
    }
}

fn simple_name(error: &AutomataError) -> &'static str {
    match error {
        AutomataError::ScriptAbort(_) => "ScriptAbortException",
        _ => "other",
    }
}

#[test]
fn entry_point_matches_kotlin() {
    let lines = RefCell::new(Vec::new());
    let mut entry = Failing {
        runs: 0,
        listener: Box::new(|e| {
            lines
                .borrow_mut()
                .push(format!("listener {}", simple_name(&e)))
        }),
    };
    entry.run();
    entry.run();
    let runs = entry.runs;
    let paused = entry
        .paused_status()
        .map_or_else(|| "null".to_owned(), |e| simple_name(&e).to_owned());
    drop(entry);
    let mut actual = lines.into_inner();
    actual.push(format!("runs {runs}"));
    actual.push(format!("pausedStatus {paused}"));
    assert_eq!(actual, expected("entry_point"));
}
