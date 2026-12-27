use automata::{AutomataResult, Clock, ScriptControl};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    pub width: i32,
    pub height: i32,
}

impl Screen {
    pub fn checked(width: i32, height: i32) -> Result<Self, String> {
        if !(1280..=8192).contains(&width)
            || !(720..=4096).contains(&height)
            || width <= height
            || i64::from(width) * i64::from(height) > 16_777_216
        {
            return Err("unsupported landscape screen dimensions".into());
        }
        Ok(Self { width, height })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Tap { x: i32, y: i32, times: i32 },
    Swipe { x1: i32, y1: i32, x2: i32, y2: i32 },
    Scroll { x1: i32, y1: i32, x2: i32, y2: i32 },
}

pub trait Port: Clock + ScriptControl {
    fn prepare(
        &self,
        _make: &dyn Fn() -> AutomataResult<crate::screen_guard::ScreenGuard>,
    ) -> AutomataResult<()> {
        Ok(())
    }
    fn message(&self, name: &'static str);
    fn screenshot_jpeg(&self) -> AutomataResult<Vec<u8>>;
    fn frame_error(&self, error: automata::AutomataError) -> automata::AutomataError {
        error
    }
    fn gesture(&self, gesture: Gesture) -> AutomataResult<()>;
}

pub const MAX_JPEG_BYTES: usize = 16 * 1024 * 1024;
