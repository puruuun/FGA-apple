use crate::port::{Gesture, MAX_JPEG_BYTES, Screen};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

const MAX_META_BYTES: usize = 4 << 20;
const MAX_EVENTS_BYTES: usize = 64 << 20;
const MAX_LINE_BYTES: usize = 1 << 20;
const MAX_ENTRIES: usize = 500_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Meta {
    format_version: u32,
    screen_width: i32,
    screen_height: i32,
    game_server: String,
    #[serde(deserialize_with = "crate::config::unique_object")]
    battle_config: Map<String, Value>,
    // Version 1 always writes this key, even when git is unavailable.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    fga_commit: Option<String>,
}

pub struct Recording {
    pub screen: Screen,
    pub game_server: String,
    pub battle_config: Value,
    pub fga_commit: Option<String>,
    pub events: Vec<Event>,
    frames: BTreeMap<u64, PathBuf>,
    lines: usize,
}

pub struct Event {
    pub line: usize,
    pub t: u64,
    pub kind: Kind,
}

pub enum Kind {
    Screenshot { frame_until: u64 },
    Gesture(Gesture),
    PerformedPinch,
    Exit { reason: String, runs: i32 },
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum WireEvent {
    Screenshot {
        t: i64,
    },
    Tap {
        t: i64,
        x: i32,
        y: i32,
        times: i32,
    },
    Swipe {
        t: i64,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
    },
    Scroll {
        t: i64,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
    },
    #[serde(rename_all = "camelCase")]
    Pinch {
        t: i64,
        ax1: i32,
        ay1: i32,
        ax2: i32,
        ay2: i32,
        bx1: i32,
        by1: i32,
        bx2: i32,
        by2: i32,
        duration_ms: i64,
        performed: bool,
    },
    Log {
        t: i64,
        text: String,
    },
    Notify {
        t: i64,
        text: String,
    },
    Exit {
        t: i64,
        reason: String,
        runs: i32,
    },
}

impl Event {
    fn parse(bytes: &[u8], line: usize) -> Result<(u64, Option<Kind>), String> {
        let invalid = || format!("invalid v1 event at line {line}");
        if bytes.len() > MAX_LINE_BYTES || !bytes.trim_ascii_start().starts_with(b"{") {
            return Err(invalid());
        }
        let event: WireEvent = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        let (t, kind) = match event {
            WireEvent::Screenshot { t } => (
                t,
                Kind::Screenshot {
                    frame_until: u64::try_from(t).map_err(|_| invalid())?,
                },
            ),
            WireEvent::Tap { t, x, y, times } if times > 0 => {
                (t, Kind::Gesture(Gesture::Tap { x, y, times }))
            }
            WireEvent::Swipe { t, x1, y1, x2, y2 } => {
                (t, Kind::Gesture(Gesture::Swipe { x1, y1, x2, y2 }))
            }
            WireEvent::Scroll { t, x1, y1, x2, y2 } => {
                (t, Kind::Gesture(Gesture::Scroll { x1, y1, x2, y2 }))
            }
            WireEvent::Pinch {
                t,
                ax1,
                ay1,
                ax2,
                ay2,
                bx1,
                by1,
                bx2,
                by2,
                duration_ms,
                performed,
            } if t >= 0 && duration_ms >= 0 => {
                let _ = (ax1, ay1, ax2, ay2, bx1, by1, bx2, by2);
                if !performed {
                    return Ok((t as u64, None));
                }
                (t, Kind::PerformedPinch)
            }
            WireEvent::Log { t, text } | WireEvent::Notify { t, text } if t >= 0 => {
                drop(text);
                return Ok((t as u64, None));
            }
            WireEvent::Exit { t, reason, runs } if runs >= 0 && !reason.is_empty() => {
                (t, Kind::Exit { reason, runs })
            }
            _ => return Err(invalid()),
        };
        Ok((u64::try_from(t).map_err(|_| invalid())?, Some(kind)))
    }
}

impl Recording {
    pub fn open(path: &Path) -> Result<Self, String> {
        require_directory(path)?;
        let bytes = read_bounded(&path.join("meta.json"), MAX_META_BYTES)
            .map_err(|_| "cannot read bounded meta.json")?;
        if !bytes.trim_ascii_start().starts_with(b"{") {
            return Err("expected a meta.json object".into());
        }
        let meta: Meta = serde_json::from_slice(&bytes).map_err(|_| "invalid v1 metadata")?;
        if meta.format_version != 1 {
            return Err("unsupported recording format version".into());
        }
        let screen = Screen::checked(meta.screen_width, meta.screen_height)?;
        let bytes = read_bounded(&path.join("events.jsonl"), MAX_EVENTS_BYTES)
            .map_err(|_| "cannot read bounded events.jsonl")?;
        if !bytes.is_empty() && !bytes.ends_with(b"\n") {
            return Err("unterminated event line".into());
        }
        let mut events = Vec::new();
        let mut lines = 0;
        let mut exited = false;
        let mut latest_start = 0;
        for bytes in bytes.split_inclusive(|&b| b == b'\n') {
            lines += 1;
            if exited || lines > MAX_ENTRIES {
                return Err(format!("unexpected event at line {lines}"));
            }
            let (t, kind) = Event::parse(bytes, lines)?;
            // Main.kt records exit after the script ends, even if earlier calls overlapped.
            exited = matches!(kind, Some(Kind::Exit { .. }));
            if exited && t < latest_start {
                return Err(format!("line {lines}: exit precedes an earlier call"));
            }
            latest_start = latest_start.max(t);
            if let Some(kind) = kind {
                events.push(Event {
                    line: lines,
                    t,
                    kind,
                });
            }
        }
        let frames = index_frames(&path.join("frames"))?;
        Ok(Self {
            screen,
            game_server: meta.game_server,
            battle_config: Value::Object(meta.battle_config),
            fga_commit: meta.fga_commit,
            events,
            frames,
            lines,
        })
    }

    pub fn complete(&self) -> bool {
        self.events
            .last()
            .is_some_and(|event| matches!(event.kind, Kind::Exit { .. }))
    }

    pub fn summary(&self) -> String {
        let screenshots = self
            .events
            .iter()
            .filter(|e| matches!(e.kind, Kind::Screenshot { .. }))
            .count();
        let gestures = self
            .events
            .iter()
            .filter(|e| matches!(e.kind, Kind::Gesture(_) | Kind::PerformedPinch))
            .count();
        format!(
            "format=1 screen={}x{} frames={} events={} screenshots={screenshots} gestures={gestures} complete={}",
            self.screen.width,
            self.screen.height,
            self.frames.len(),
            self.lines,
            self.complete()
        )
    }

    pub fn frame_at(&self, t: u64) -> Option<(u64, &Path)> {
        self.frames
            .range(..=t)
            .next_back()
            .map(|(&time, path)| (time, path.as_path()))
    }
}

fn plain_metadata(path: &Path) -> Option<fs::Metadata> {
    let metadata = path.symlink_metadata().ok()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return None;
        }
    }
    Some(metadata)
}

fn require_directory(path: &Path) -> Result<(), String> {
    if plain_metadata(path).is_some_and(|m| m.is_dir()) {
        Ok(())
    } else {
        Err("missing or unsafe recording directory".into())
    }
}

fn index_frames(path: &Path) -> Result<BTreeMap<u64, PathBuf>, String> {
    require_directory(path)?;
    let mut frames = BTreeMap::new();
    for entry in fs::read_dir(path).map_err(|_| "cannot list frames")? {
        let path = entry.map_err(|_| "cannot inspect frame")?.path();
        let time = path
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix(".jpg"))
            .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|s| s.parse::<i64>().ok())
            .ok_or("invalid frame timestamp")?;
        if frames.len() >= MAX_ENTRIES || !regular_file(&path, 1..=MAX_JPEG_BYTES as u64) {
            return Err("invalid frame file or frame limit exceeded".into());
        }
        if frames.insert(time as u64, path).is_some() {
            return Err("duplicate frame timestamp".into());
        }
    }
    Ok(frames)
}

fn regular_file(path: &Path, range: std::ops::RangeInclusive<u64>) -> bool {
    plain_metadata(path).is_some_and(|m| m.is_file() && range.contains(&m.len()))
}

fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, ()> {
    if !regular_file(path, 0..=limit as u64) {
        return Err(());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|_| ())?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() > limit {
        return Err(());
    }
    Ok(bytes)
}

pub fn read_frame(path: &Path) -> Result<Vec<u8>, String> {
    require_directory(path.parent().ok_or("missing frame directory")?)?;
    read_bounded(path, MAX_JPEG_BYTES).map_err(|_| "cannot read frame".into())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    const META: &str = r#"{"formatVersion":1,"screenWidth":1280,"screenHeight":720,"gameServer":"Kr","battleConfig":{"name":"private"},"fgaCommit":null}"#;
    pub const EXIT: &str = "{\"t\":38,\"type\":\"exit\",\"reason\":\"LimitRuns\",\"runs\":1}\n";
    pub const SHOT: &str = "{\"t\":10,\"type\":\"screenshot\"}\n";
    pub const TAP: &str = "{\"t\":20,\"type\":\"tap\",\"x\":123,\"y\":456,\"times\":2}\n";

    pub struct Fixture(pub PathBuf);
    impl Fixture {
        pub fn new(events: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "cli-recording-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            let fixture = Self(dir);
            fs::create_dir(fixture.0.join("frames")).unwrap();
            fixture.write("meta.json", META);
            fixture.write("events.jsonl", events);
            fixture.write("frames/00000009.jpg", "early");
            fixture
        }
        pub fn write(&self, name: &str, bytes: &str) {
            fs::write(self.0.join(name), bytes).unwrap();
        }
        pub fn open(&self) -> Result<Recording, String> {
            Recording::open(&self.0)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn inspection_omits_private_fields_and_distinguishes_partial_logs() {
        let dir = Fixture::new(&format!("{SHOT}{TAP}"));
        let r = dir.open().unwrap();
        assert!(!r.complete());
        assert!(r.summary().contains("gestures=1"));
        assert!(!r.summary().contains("private"));
        assert_eq!(r.game_server, "Kr");
        assert_eq!(r.battle_config["name"], "private");
        assert_eq!(r.fga_commit, None);
        assert_eq!(r.screen.width, 1280);
        dir.write("events.jsonl", &format!("{SHOT}{TAP}{EXIT}"));
        assert!(dir.open().unwrap().complete());
    }

    #[test]
    fn invalid_meta_events_and_duplicate_numeric_frame_times_are_rejected() {
        let dir = Fixture::new(EXIT);
        assert!(dir.open().is_ok());
        for invalid in [
            r#"[1,1280,720,"Kr",{},null]"#.into(),
            META.replace(",\"fgaCommit\":null", ""),
            META.replace("null", "123"),
            META.replace("Version\":1", "Version\":2"),
            META.replace("1280", "1280,\"private\":0"),
            META.replace("{\"name\":\"private\"}", "[]"),
        ] {
            dir.write("meta.json", &invalid);
            assert!(dir.open().is_err());
        }
        dir.write("meta.json", META);
        for invalid in [
            "[10,\"screenshot\"]\n".into(),
            "[\"screenshot\",10]\n".into(),
            EXIT.trim_end().to_string(),
            format!("{EXIT}{SHOT}"),
            format!("{EXIT}{EXIT}"),
            EXIT.replace("38", "-1"),
            EXIT.replace("38", "3.8"),
            EXIT.replace("runs\":1", "runs\":-1"),
            TAP.replace("times\":2", "times\":0"),
            TAP.replace("123", "123,\"x\":4"),
            SHOT.replace("screenshot", "private"),
            SHOT.replace("10", "10,\"extra\":true"),
            "{\"t\":1,\"type\":\"notify\",\"text\":true}\n".into(),
            "{\"t\":1,\"type\":\"log\"}\n".into(),
        ] {
            dir.write("events.jsonl", &invalid);
            assert!(
                dir.open().is_err_and(|e| !e.contains("private")),
                "{invalid}"
            );
        }
        dir.write("events.jsonl", EXIT);
        dir.write("frames/9.jpg", "duplicate");
        assert!(dir.open().is_err());
    }

    #[test]
    fn empty_oversized_or_non_regular_frames_are_not_indexed() {
        let dir = Fixture::new(EXIT);
        let path = dir.0.join("frames/10.jpg");
        dir.write("frames/10.jpg", "");
        assert!(dir.open().is_err());
        fs::File::create(&path)
            .unwrap()
            .set_len((MAX_JPEG_BYTES + 1) as u64)
            .unwrap();
        assert!(dir.open().is_err());
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(dir.open().is_err());
    }

    #[test]
    fn exit_cannot_predate_even_an_informational_event() {
        let dir = Fixture::new(&format!(
            "{{\"t\":39,\"type\":\"log\",\"text\":\"unpublished\"}}\n{SHOT}{EXIT}"
        ));
        assert!(
            dir.open()
                .is_err_and(|e| e.contains("line 3") && !e.contains("unpublished"))
        );
    }
}
