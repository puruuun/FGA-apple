use crate::port::{Gesture, MAX_JPEG_BYTES, Port, Screen};
use crate::screen_guard::ScreenGuard;
use automata::{AutomataError, AutomataResult, Clock, ScriptAbortException, ScriptControl, Sleep};
use std::cell::{Cell, OnceCell, RefCell};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub trait Transport {
    /// Return the JPEG and its age in milliseconds at delivery.
    fn frame(&mut self) -> Result<(Vec<u8>, u64), String>;
    /// Send one command and return the reply without its line terminator.
    fn command(&mut self, line: &str, timeout: Duration) -> Result<String, String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    pub click_hold_ms: u64,
    pub click_wait_ms: u64,
    pub swipe_ms: u64,
    pub swipe_wait_ms: u64,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            click_hold_ms: 50,
            click_wait_ms: 300,
            swipe_ms: 300,
            swipe_wait_ms: 700,
        }
    }
}

const COMMAND_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_AGE_MS: u64 = 2000;
const FRAME_POLL: Duration = Duration::from_millis(50);
const COORD_MAX: i32 = 32767;

pub fn stop_requested(marker: &std::path::Path) -> Result<bool, &'static str> {
    match marker.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = marker.parent().filter(|p| !p.as_os_str().is_empty());
            if parent.is_some_and(|p| !p.is_dir()) {
                return Err("stop directory unavailable");
            }
            Ok(false)
        }
        Err(_) => Err("cannot check stop marker"),
    }
}

enum Delivery {
    Sent,
    ScreenChanged,
}

type ConfirmTap = dyn Fn(&[u8], Gesture) -> AutomataResult<bool>;

pub struct Live {
    transport: RefCell<Box<dyn Transport>>,
    screen: Screen,
    dry_run: bool,
    timing: Timing,
    stop: PathBuf,
    started: Instant,
    stopped: Cell<bool>,
    error: Cell<Option<&'static str>>,
    valid_until: Cell<Option<Instant>>,
    last_input_ack: Cell<Option<Instant>>,
    guard: OnceCell<Box<ConfirmTap>>,
}

impl Live {
    pub fn new(
        transport: Box<dyn Transport>,
        screen: Screen,
        avoid: Option<(i32, i32)>,
        timing: Timing,
        stop: PathBuf,
    ) -> Result<Self, String> {
        Screen::checked(screen.width, screen.height)?;
        if timing.click_hold_ms > i32::MAX as u64
            || !(1..=i32::MAX as u64).contains(&timing.swipe_ms)
        {
            return Err("invalid firmware gesture duration".into());
        }
        let live = Self {
            transport: RefCell::new(transport),
            screen,
            dry_run: avoid.is_none(),
            timing,
            stop,
            started: Instant::now(),
            stopped: Cell::new(false),
            error: Cell::new(None),
            valid_until: Cell::new(None),
            last_input_ack: Cell::new(None),
            guard: OnceCell::new(),
        };
        live.check().map_err(|e| e.to_string())?;
        if let Some((lo, hi)) = avoid {
            if lo < 0 || hi <= lo || hi > COORD_MAX {
                return Err("invalid calibrated avoidance band".into());
            }
            let status = live
                .command("STAT", COMMAND_TIMEOUT)
                .map_err(|e| e.to_string())?;
            let mut fields = status.split_ascii_whitespace();
            let ok = fields.next() == Some("OK");
            let ready = [
                ("connected=", "1"),
                ("encrypted=", "1"),
                ("hidsub=", "1"),
                ("down=", "0"),
            ]
            .into_iter()
            .all(|(key, want)| {
                fields
                    .clone()
                    .filter_map(|s| s.strip_prefix(key))
                    .eq([want])
            });
            if status.contains(['\r', '\n']) || !ok || !ready {
                return Err("board connection or HID readiness not confirmed".into());
            }
            live.ack(&format!("AVOID {lo} {hi}"), COMMAND_TIMEOUT)
                .map_err(|e| e.to_string())?;
        }
        Ok(live)
    }

    pub fn failure(&self) -> Option<String> {
        self.error.get().map(str::to_owned)
    }

    fn fail(&self, message: &'static str) -> AutomataError {
        self.error.set(Some(message));
        AutomataError::Platform(message.into())
    }

    fn check(&self) -> AutomataResult<()> {
        if let Some(message) = self.failure() {
            return Err(AutomataError::Platform(message));
        }
        if self.stopped.get() || stop_requested(&self.stop).map_err(|message| self.fail(message))? {
            self.stopped.set(true);
            return Err(ScriptAbortException.into());
        }
        Ok(())
    }

    fn wait(&self, duration: Duration) -> AutomataResult<()> {
        match self.sleep(duration)? {
            Sleep::Elapsed => Ok(()),
            Sleep::ExitRequested => Err(ScriptAbortException.into()),
        }
    }

    fn command(&self, line: &str, timeout: Duration) -> AutomataResult<String> {
        self.check()?;
        let start = Instant::now();
        let reply = self
            .transport
            .borrow_mut()
            .command(line, timeout)
            .map_err(|_| self.fail("board communication failed"))?;
        if start.elapsed() > timeout {
            return Err(self.fail("board response timed out"));
        }
        self.check()?;
        Ok(reply)
    }

    fn ack(&self, line: &str, timeout: Duration) -> AutomataResult<()> {
        if self.command(line, timeout)? != "OK" {
            return Err(self.fail("board did not acknowledge command"));
        }
        Ok(())
    }

    fn point(&self, x: i32, y: i32) -> AutomataResult<(i32, i32)> {
        if !(0..self.screen.width).contains(&x) || !(0..self.screen.height).contains(&y) {
            return Err(self.fail("gesture outside screen"));
        }
        Ok((
            x * COORD_MAX / self.screen.width,
            y * COORD_MAX / self.screen.height,
        ))
    }

    fn send(&self, pending: Gesture, line: &str, timeout: Duration) -> AutomataResult<Delivery> {
        self.check()?;
        let deadline = self
            .valid_until
            .get()
            .ok_or_else(|| self.fail("input before first screenshot"))?;
        // A tap can change the screen before its frame expires.
        let burst = matches!(pending, Gesture::Tap { times, .. } if times > 1);
        if burst || Instant::now() > deadline {
            let bytes = self.screenshot_jpeg()?;
            let confirm = self
                .guard
                .get()
                .ok_or_else(|| self.fail("missing screen guard"))?;
            let confirmed =
                confirm(&bytes, pending).map_err(|_| self.fail("invalid refreshed frame"))?;
            if self
                .valid_until
                .get()
                .is_none_or(|until| Instant::now() > until)
            {
                return Err(self.fail("refreshed frame expired"));
            }
            // This check authorizes a single tap, not another gesture.
            self.valid_until.set(Some(deadline));
            self.check()?;
            if !confirmed {
                // Return control to the script without sending the remaining taps.
                if burst {
                    return Ok(Delivery::ScreenChanged);
                }
                return Err(self.fail("expired input no longer matches the screen"));
            }
        }
        if self.dry_run {
            eprintln!("[dry-run] {line}");
        } else {
            self.ack(line, timeout)?;
            self.last_input_ack.set(Some(Instant::now()));
        }
        Ok(Delivery::Sent)
    }
}

impl ScriptControl for Live {
    fn is_exit_requested(&self) -> bool {
        self.check().is_err()
    }

    fn is_paused(&self) -> bool {
        false
    }

    fn wait_while_paused(&self) -> AutomataResult<()> {
        self.check()
    }
}

impl Clock for Live {
    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn sleep(&self, duration: Duration) -> AutomataResult<Sleep> {
        let start = Instant::now();
        loop {
            if let Err(error) = self.check() {
                return if error.is_script_abort() {
                    Ok(Sleep::ExitRequested)
                } else {
                    Err(error)
                };
            }
            let remaining = duration.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return Ok(Sleep::Elapsed);
            }
            std::thread::sleep(remaining.min(Duration::from_millis(50)));
        }
    }
}

impl Port for Live {
    fn prepare(&self, make: &dyn Fn() -> AutomataResult<ScreenGuard>) -> AutomataResult<()> {
        let guard = make()?;
        self.guard
            .set(Box::new(move |frame, tap| guard.confirms(frame, tap)))
            .map_err(|_| self.fail("session already prepared"))
    }

    fn message(&self, name: &'static str) {
        eprintln!("[script] {name}");
    }

    fn screenshot_jpeg(&self) -> AutomataResult<Vec<u8>> {
        let after = self.last_input_ack.get();
        if let Some(ack) = after
            && let Some(delay) = FRAME_POLL.checked_sub(ack.elapsed())
        {
            self.wait(delay)?;
        }
        loop {
            self.check()?;
            let requested = Instant::now();
            let (bytes, age) = self
                .transport
                .borrow_mut()
                .frame()
                .map_err(|_| self.fail("frame capture failed"))?;
            let received = Instant::now();
            self.check()?;
            if bytes.is_empty() || bytes.len() > MAX_JPEG_BYTES {
                return Err(self.fail("invalid frame size"));
            }
            if age > MAX_AGE_MS {
                return Err(self.fail("stale frame"));
            }
            // mac-capture may publish only every 250 ms. /frame reports the file's
            // age in whole milliseconds. Require a strictly newer file even when
            // the request itself took time or the reported age was rounded down.
            if after.is_some_and(|ack| requested.duration_since(ack).as_millis() <= u128::from(age))
            {
                self.wait(FRAME_POLL)?;
                continue;
            }
            self.valid_until
                .set(Some(received + Duration::from_millis(MAX_AGE_MS - age)));
            return Ok(bytes);
        }
    }

    fn frame_error(&self, _: AutomataError) -> AutomataError {
        self.fail("invalid JPEG frame or dimensions")
    }

    fn gesture(&self, gesture: Gesture) -> AutomataResult<()> {
        self.check()?;
        let wait_ms = match gesture {
            Gesture::Tap { x, y, times } => {
                let (x, y) = self.point(x, y)?;
                if times < 1 {
                    return Err(self.fail("invalid repetition count"));
                }
                let line = format!("TAP {x} {y} {}", self.timing.click_hold_ms);
                for _ in 0..times {
                    if let Delivery::ScreenChanged = self.send(gesture, &line, COMMAND_TIMEOUT)? {
                        break;
                    }
                }
                self.timing.click_wait_ms
            }
            Gesture::Swipe { x1, y1, x2, y2 } | Gesture::Scroll { x1, y1, x2, y2 } => {
                let (x1, y1) = self.point(x1, y1)?;
                let (x2, y2) = self.point(x2, y2)?;
                let duration = if matches!(gesture, Gesture::Scroll { .. }) {
                    self.timing.swipe_ms.max(600)
                } else {
                    self.timing.swipe_ms
                };
                self.send(
                    gesture,
                    &format!("SWIPE {x1} {y1} {x2} {y2} {duration}"),
                    COMMAND_TIMEOUT + Duration::from_millis(duration),
                )?;
                self.timing.swipe_wait_ms
            }
        };
        self.wait(Duration::from_millis(wait_ms))
    }
}
#[allow(clippy::unwrap_used)]
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::rc::Rc;

    const SCREEN: Screen = Screen {
        width: 1280,
        height: 720,
    };
    const BAND: Option<(i32, i32)> = Some((15040, 16480));
    const TAP: Gesture = Gesture::Tap {
        x: 640,
        y: 360,
        times: 2,
    };
    const FAST: Timing = Timing {
        click_hold_ms: 50,
        click_wait_ms: 0,
        swipe_ms: 300,
        swipe_wait_ms: 0,
    };
    const STAT: &str = "OK connected=1 encrypted=1 hidsub=1 x=16383 y=16383 down=0 avoid=0-0 settle=60 hold=50 step=12 after=100";
    #[derive(Default)]
    struct Log {
        commands: Vec<(String, u64)>,
        frames: usize,
    }
    struct Fake {
        log: Rc<RefCell<Log>>,
        replies: VecDeque<&'static str>,
        frames: VecDeque<(Vec<u8>, u64)>,
        stop_after: Option<(usize, PathBuf)>,
    }

    impl Fake {
        fn new(replies: &[&'static str]) -> Self {
            Self {
                log: Rc::default(),
                replies: replies.iter().copied().collect(),
                frames: VecDeque::from([(jpeg(), 10)]),
                stop_after: None,
            }
        }
        fn open(self, band: Option<(i32, i32)>) -> Result<Live, String> {
            self.timed(band, FAST)
        }

        fn timed(self, band: Option<(i32, i32)>, timing: Timing) -> Result<Live, String> {
            let stop = self.stop_after.as_ref().map_or_else(
                || PathBuf::from("no-such-live-test-marker"),
                |(_, p)| p.clone(),
            );
            Live::new(Box::new(self), SCREEN, band, timing, stop)
        }

        // A known two-tap target for the transport protocol tests. Session tests
        // exercise the actual game templates and transitions.
        fn prepared(self, band: Option<(i32, i32)>, timing: Timing) -> Live {
            self.with_frames(band, timing, &[10; 3])
        }

        fn with_frames(mut self, band: Option<(i32, i32)>, timing: Timing, ages: &[u64]) -> Live {
            use image::{GrayImage, Luma, codecs::jpeg::JpegEncoder, imageops};
            let mut frame = GrayImage::from_pixel(1280, 720, Luma([90]));
            imageops::replace(
                &mut frame,
                &GrayImage::from_pixel(32, 32, Luma([210])),
                624,
                344,
            );
            let mut known = Vec::new();
            JpegEncoder::new(&mut known).encode_image(&frame).unwrap();
            self.frames = ages.iter().map(|&age| (known.clone(), age)).collect();
            let live = self.timed(band, timing).unwrap();
            assert!(
                live.guard
                    .set(Box::new(move |bytes, tap| {
                        Ok(tap == TAP && bytes == known)
                    }))
                    .is_ok()
            );
            live
        }
    }

    fn jpeg() -> Vec<u8> {
        static FRAME: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        FRAME
            .get_or_init(|| {
                let mut buf = Vec::new();
                image::codecs::jpeg::JpegEncoder::new(&mut buf)
                    .encode(
                        &vec![0; 1280 * 720],
                        1280,
                        720,
                        image::ExtendedColorType::L8,
                    )
                    .unwrap();
                buf
            })
            .clone()
    }

    impl Transport for Fake {
        fn frame(&mut self) -> Result<(Vec<u8>, u64), String> {
            self.log.borrow_mut().frames += 1;
            self.frames
                .pop_front()
                .ok_or_else(|| "private frame failure".to_owned())
        }
        fn command(&mut self, line: &str, timeout: Duration) -> Result<String, String> {
            let mut log = self.log.borrow_mut();
            log.commands
                .push((line.to_owned(), timeout.as_millis() as u64));
            if let Some((count, path)) = &self.stop_after
                && log.commands.len() == *count
            {
                std::fs::File::create_new(path).unwrap();
            }
            self.replies
                .pop_front()
                .map(str::to_owned)
                .ok_or_else(|| "private port failure".to_owned())
        }
    }

    #[test]
    fn a_repeated_tap_without_a_screen_guard_cannot_start() {
        let mut fake = Fake::new(&[STAT, "OK", "OK", "OK"]);
        fake.frames.push_back((jpeg(), 0));
        let log = fake.log.clone();
        let live = fake.open(BAND).unwrap();
        live.screenshot_jpeg().unwrap();
        assert!(live.gesture(TAP).is_err());
        assert_eq!(log.borrow().commands.len(), 2);
        assert!(live.is_exit_requested());
    }

    #[test]
    fn post_ack_capture_skips_cached_frames_even_outside_a_burst() {
        let fake = Fake::new(&[STAT, "OK", "OK"]);
        let log = fake.log.clone();
        let live = fake.with_frames(BAND, FAST, &[0, 900, 10]);
        live.screenshot_jpeg().unwrap();
        live.gesture(Gesture::Tap {
            x: 640,
            y: 360,
            times: 1,
        })
        .unwrap();
        live.screenshot_jpeg().unwrap();
        assert_eq!(log.borrow().frames, 3);
        assert_eq!(log.borrow().commands.len(), 3);
    }

    #[test]
    fn post_ack_capture_requires_new_evidence_before_resuming_a_burst() {
        for fresh in [false, true] {
            let mut ages = vec![10, 10, 900];
            if fresh {
                ages.push(10);
            }
            let fake = Fake::new(&[STAT, "OK", "OK", "OK"]);
            let log = fake.log.clone();
            let live = fake.with_frames(BAND, FAST, &ages);
            live.screenshot_jpeg().unwrap();
            let result = live.gesture(TAP);
            assert_eq!(log.borrow().frames, 4);
            if fresh {
                result.unwrap();
                assert_eq!(log.borrow().commands.len(), 4);
            } else {
                assert!(result.is_err());
                assert!(live.is_exit_requested());
                assert_eq!(log.borrow().commands.len(), 3);
            }
        }
    }

    #[test]
    fn starts_in_order_then_scales_and_waits_for_each_ack() {
        let fake = Fake::new(&[STAT, "OK", "OK", "OK", "OK", "OK"]);
        let log = fake.log.clone();
        let live = fake.prepared(BAND, FAST);
        live.screenshot_jpeg().unwrap();
        live.gesture(TAP).unwrap();
        live.gesture(Gesture::Swipe {
            x1: 0,
            y1: 0,
            x2: 1279,
            y2: 719,
        })
        .unwrap();
        live.gesture(Gesture::Scroll {
            x1: 1,
            y1: 1,
            x2: 640,
            y2: 360,
        })
        .unwrap();
        assert_eq!(
            log.borrow().commands,
            [
                ("STAT".into(), 5000),
                ("AVOID 15040 16480".into(), 5000),
                ("TAP 16383 16383 50".into(), 5000),
                ("TAP 16383 16383 50".into(), 5000),
                ("SWIPE 0 0 32741 32721 300".into(), 5300),
                ("SWIPE 25 45 16383 16383 600".into(), 5600)
            ]
        );
    }

    #[test]
    fn dry_run_only_reads_frames() {
        let fake = Fake::new(&[]);
        let log = fake.log.clone();
        let live = fake.prepared(None, FAST);
        live.screenshot_jpeg().unwrap();
        live.gesture(TAP).unwrap();
        assert!(log.borrow().commands.is_empty());
        assert_eq!(log.borrow().frames, 3);
    }

    #[test]
    fn rejects_ambiguous_handshakes_and_missing_calibration() {
        for stat in [
            "ERR disconnected=1",
            "OK disconnected=1",
            "OK connected=10",
            "OK connected=0 connected=1",
            "OK connected=1",
            "OK connected=1 encrypted=1 hidsub=0 down=0",
            "OK connected=1 encrypted=1 hidsub=-1 down=0",
            "OK connected=1 encrypted=1 hidsub=1 down=1",
            "OK connected=1 encrypted=1 hidsub=1 hidsub=0 down=0",
            "OK connected=0 connected=1 encrypted=1 hidsub=1 down=0",
            "OK connected=1 encrypted=0 hidsub=1 down=0",
            "OKAY connected=1",
        ] {
            let fake = Fake::new(&[stat, "OK"]);
            let log = fake.log.clone();
            assert!(fake.open(BAND).is_err());
            assert_eq!(log.borrow().commands.len(), 1);
        }
        assert!(Fake::new(&[STAT, "OK PONG"]).open(BAND).is_err());
        for band in [(0, 0), (10, 10), (-1, 1), (20, 19), (20, 32768)] {
            let fake = Fake::new(&[]);
            let log = fake.log.clone();
            assert!(fake.open(Some(band)).is_err());
            assert!(log.borrow().commands.is_empty());
        }
    }

    #[test]
    fn failed_ack_disables_further_io_without_leaking_transport_errors() {
        for replies in [
            &[STAT, "OK", "ERR send failed"][..],
            &[STAT, "OK", "OKAY"],
            &[STAT, "OK"],
        ] {
            let fake = Fake::new(replies);
            let log = fake.log.clone();
            let live = fake.prepared(BAND, FAST);
            live.screenshot_jpeg().unwrap();
            assert!(live.gesture(TAP).is_err());
            assert!(live.is_exit_requested());
            assert!(!live.failure().unwrap().contains("private"));
            assert!(live.screenshot_jpeg().is_err());
            assert!(live.gesture(TAP).is_err());
            assert_eq!(log.borrow().commands.len(), 3);
            assert_eq!(log.borrow().frames, 2);
        }
    }

    #[test]
    fn missing_stale_or_oversize_frames_stop_input() {
        for frames in [
            vec![],
            vec![(vec![], 0)],
            vec![(jpeg(), 2001)],
            vec![(vec![0; MAX_JPEG_BYTES + 1], 0)],
        ] {
            let mut fake = Fake::new(&[STAT, "OK"]);
            fake.frames = frames.into();
            let log = fake.log.clone();
            let live = fake.open(BAND).unwrap();
            assert!(live.screenshot_jpeg().is_err());
            assert!(live.gesture(TAP).is_err());
            assert_eq!(log.borrow().commands.len(), 2);
        }
    }

    #[test]
    fn rejects_input_without_frame_and_off_screen_coordinates() {
        for gesture in [
            TAP,
            Gesture::Tap {
                x: -1,
                y: 1,
                times: 1,
            },
            Gesture::Tap {
                x: 0,
                y: 0,
                times: 0,
            },
            Gesture::Swipe {
                x1: 0,
                y1: 0,
                x2: 1280,
                y2: 1,
            },
            Gesture::Scroll {
                x1: 0,
                y1: 720,
                x2: 1,
                y2: 1,
            },
        ] {
            let fake = Fake::new(&[STAT, "OK"]);
            let log = fake.log.clone();
            let live = fake.open(BAND).unwrap();
            if gesture != TAP {
                live.screenshot_jpeg().unwrap();
            }
            assert!(live.gesture(gesture).is_err());
            assert_eq!(log.borrow().commands.len(), 2);
        }
    }

    #[test]
    fn stop_after_ack_blocks_remaining_taps_and_waits() {
        let path = marker("ack");
        let mut fake = Fake::new(&[STAT, "OK", "OK", "OK"]);
        fake.stop_after = Some((3, path.clone()));
        let log = fake.log.clone();
        let live = fake.prepared(BAND, FAST);
        live.screenshot_jpeg().unwrap();
        let result = live.gesture(TAP);
        std::fs::remove_file(path).unwrap();
        assert!(result.unwrap_err().is_script_abort());
        assert_eq!(
            live.sleep(Duration::from_secs(1)).unwrap(),
            Sleep::ExitRequested
        );
        assert_eq!(log.borrow().commands.len(), 3);
    }

    #[test]
    fn a_fresh_jpeg_without_screen_evidence_never_authorizes_an_expired_input() {
        for (bytes, age) in [(jpeg(), 1), (jpeg(), 2001), (vec![0, 1], 1)] {
            let mut fake = Fake::new(&[STAT, "OK", "OK", "OK"]);
            fake.frames[0].1 = 2000;
            fake.frames.push_back((bytes, age));
            let log = fake.log.clone();
            let live = fake.open(BAND).unwrap();
            live.screenshot_jpeg().unwrap();
            live.sleep(Duration::from_millis(1)).unwrap();
            assert!(live.gesture(TAP).is_err());
            assert_eq!(log.borrow().frames, 2);
            assert_eq!(log.borrow().commands.len(), 2);
        }
    }
    #[test]
    fn timings_are_applied_after_ack() {
        assert_eq!(
            Timing::default(),
            Timing {
                click_wait_ms: 300,
                swipe_wait_ms: 700,
                ..FAST
            }
        );
        let fake = Fake::new(&[STAT, "OK", "OK", "OK", "OK"]);
        let log = fake.log.clone();
        let timing = Timing {
            click_wait_ms: 8,
            swipe_wait_ms: 12,
            swipe_ms: 850,
            ..FAST
        };
        let live = fake.prepared(BAND, timing);
        live.screenshot_jpeg().unwrap();
        let start = live.now();
        live.gesture(TAP).unwrap();
        assert!(live.now() - start >= Duration::from_millis(8));
        let start = live.now();
        live.gesture(Gesture::Scroll {
            x1: 0,
            y1: 0,
            x2: 1,
            y2: 1,
        })
        .unwrap();
        assert!(live.now() - start >= Duration::from_millis(12));
        assert_eq!(
            log.borrow().commands[4],
            ("SWIPE 0 0 25 45 850".into(), 5850)
        );
    }

    fn marker(name: &str) -> PathBuf {
        PathBuf::from(format!(
            "fga-live-test-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ))
    }

    #[test]
    fn stop_marker_prevents_startup_and_interrupts_a_running_wait() {
        let path = marker("interrupt");
        std::fs::File::create_new(&path).unwrap();
        let fake = Fake::new(&[STAT, "OK"]);
        let log = fake.log.clone();
        let startup = Live::new(Box::new(fake), SCREEN, BAND, FAST, path.clone());
        std::fs::remove_file(&path).unwrap();
        assert!(startup.is_err());
        assert!(log.borrow().commands.is_empty());
        let fake = Fake::new(&[]);
        let live = Live::new(Box::new(fake), SCREEN, None, FAST, path.clone()).unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(20));
                std::fs::File::create_new(&path).unwrap();
            });
            let result = live.sleep(Duration::from_secs(1));
            std::fs::remove_file(&path).unwrap();
            assert_eq!(result.unwrap(), Sleep::ExitRequested);
            assert!(live.is_exit_requested());
            assert!(live.screenshot_jpeg().unwrap_err().is_script_abort());
        });
    }

    #[test]
    fn party_taps_match_the_three_turn_wait_traces() {
        for (width, height, x, y, line) in [
            (1280, 720, 1200, 675, "TAP 30719 30719 50"),
            (2400, 1080, 2138, 960, "TAP 29189 29126 50"),
            (2622, 1206, 2329, 1072, "TAP 29105 29126 50"),
        ] {
            let mut fake = Fake::new(&[STAT, "OK", "OK"]);
            let mut bytes = Vec::new();
            image::codecs::jpeg::JpegEncoder::new(&mut bytes)
                .encode(
                    &vec![0; (width * height) as usize],
                    width as u32,
                    height as u32,
                    image::ExtendedColorType::L8,
                )
                .unwrap();
            fake.frames = VecDeque::from([(bytes, 10)]);
            let log = fake.log.clone();
            let live = Live::new(
                Box::new(fake),
                Screen { width, height },
                BAND,
                FAST,
                marker("party"),
            )
            .unwrap();
            live.screenshot_jpeg().unwrap();
            live.gesture(Gesture::Tap { x, y, times: 1 }).unwrap();
            assert_eq!(log.borrow().commands[2].0, line);
        }
    }

    #[test]
    fn losing_the_stop_directory_stops_repeated_input() {
        let dir = std::env::temp_dir()
            .join("codex/pc-runner")
            .join(format!("lost-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = Fake::new(&[STAT, "OK", "OK", "OK"]);
        let log = fake.log.clone();
        let live = Live::new(
            Box::new(fake),
            SCREEN,
            Some((100, 200)),
            FAST,
            dir.join("stop"),
        )
        .unwrap();
        live.screenshot_jpeg().unwrap();
        std::fs::remove_dir(&dir).unwrap();
        let attempt = live.gesture(Gesture::Tap {
            x: 640,
            y: 360,
            times: 2,
        });
        assert!(attempt.is_err());
        assert_eq!(log.borrow().commands.len(), 2);
    }
}
