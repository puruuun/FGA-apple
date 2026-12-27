use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crate::live::Transport;
use crate::port::MAX_JPEG_BYTES;

const DRIVER: &str = include_str!("../pc_transport.py");
const BAD_MESSAGE: &str = "invalid transport response";
const FAILED: &str = "PC transport failed";

enum Reply {
    Ready,
    Frame(Vec<u8>, u64),
    Board(String),
}

fn response(input: &mut impl BufRead) -> Result<Reply, String> {
    let mut bytes = Vec::new();
    input
        .take(513)
        .read_until(b'\n', &mut bytes)
        .map_err(|_| FAILED)?;
    if bytes.len() > 512
        || bytes.pop() != Some(b'\n')
        || bytes.iter().any(|c| !c.is_ascii() || c.is_ascii_control())
    {
        return Err(BAD_MESSAGE.into());
    }
    let header = std::str::from_utf8(&bytes).map_err(|_| BAD_MESSAGE)?;
    if header == "READY" {
        return Ok(Reply::Ready);
    }
    if let Some(line) = header.strip_prefix("ACK ")
        && (line == "OK" || line.starts_with("OK "))
    {
        return Ok(Reply::Board(line.into()));
    }
    if let Some(fields) = header.strip_prefix("FRAME ") {
        let (age, size) = fields.split_once(' ').ok_or(BAD_MESSAGE)?;
        let age = age.parse::<u64>().map_err(|_| BAD_MESSAGE)?;
        let size = size.parse::<usize>().map_err(|_| BAD_MESSAGE)?;
        if !(1..=MAX_JPEG_BYTES).contains(&size) {
            return Err(BAD_MESSAGE.into());
        }
        let mut data = vec![0; size];
        input.read_exact(&mut data).map_err(|_| FAILED)?;
        return Ok(Reply::Frame(data, age));
    }
    Err(FAILED.to_owned())
}

fn receive(rx: &Receiver<Result<Reply, String>>, timeout: Duration) -> Result<Reply, String> {
    rx.recv_timeout(timeout)
        .map_err(|_| "PC transport disconnected or timed out")?
}

struct Bridge {
    child: Child,
    stdin: Option<ChildStdin>,
    replies: Receiver<Result<Reply, String>>,
}

impl Drop for Bridge {
    fn drop(&mut self) {
        drop(self.stdin.take());
        // Give the driver a chance to close the serial port on EOF. A hung
        // driver must not block the caller or acknowledge a subsequent run.
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(250) {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn python() -> Command {
    if cfg!(windows) {
        if let Some(root) = std::env::var_os("VIRTUAL_ENV") {
            return Command::new(std::path::Path::new(&root).join("Scripts/python.exe"));
        }
        // python.exe can be a Windows Store alias even with the Python launcher installed.
        let mut launcher = Command::new("py.exe");
        launcher.arg("-3");
        launcher
    } else {
        Command::new("python3")
    }
}

pub fn open(url: &str, port: Option<&str>) -> Result<Box<dyn Transport>, String> {
    let settings = serde_json::json!({"frameUrl":url, "serialPort":port}).to_string();
    if settings.len() > 2048 {
        return Err("transport settings too long".into());
    }
    let mut process = python();
    process.args(["-I", "-B", "-u", "-c", DRIVER]);
    let mut bridge = Bridge::spawn(process)?;
    let reply = bridge.exchange(&settings, Duration::from_secs(5))?;
    if !matches!(reply, Reply::Ready) {
        return Err(BAD_MESSAGE.into());
    }
    Ok(Box::new(bridge))
}

impl Bridge {
    fn spawn(mut process: Command) -> Result<Self, String> {
        let child = process
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "cannot start Python 3 transport")?;
        let (tx, replies) = mpsc::sync_channel(1);
        let mut bridge = Self {
            child,
            stdin: None,
            replies,
        };
        bridge.stdin = bridge.child.stdin.take();
        let stdout = bridge.child.stdout.take().ok_or(FAILED)?;
        thread::Builder::new()
            .name("pc-responses".into())
            .spawn(move || {
                let mut input = BufReader::new(stdout);
                loop {
                    let result = response(&mut input);
                    let failed = result.is_err();
                    if tx.send(result).is_err() || failed {
                        break;
                    }
                }
            })
            .map_err(|_| FAILED)?;
        Ok(bridge)
    }

    fn exchange(&mut self, line: &str, timeout: Duration) -> Result<Reply, String> {
        if line.contains(['\n', '\r']) || line.len() > 2048 {
            return Err("invalid request".into());
        }
        let stream = self.stdin.as_mut().ok_or(FAILED)?;
        writeln!(stream, "{line}")
            .and_then(|_| stream.flush())
            .map_err(|_| FAILED)?;
        receive(&self.replies, timeout)
    }
}

impl Transport for Bridge {
    fn frame(&mut self) -> Result<(Vec<u8>, u64), String> {
        let start = Instant::now();
        let Reply::Frame(bytes, age) = self.exchange("FRAME", Duration::from_secs(8))? else {
            return Err(BAD_MESSAGE.into());
        };
        // The age header precedes the download and the pipe transfer.
        Ok((
            bytes,
            age.saturating_add(start.elapsed().as_millis() as u64),
        ))
    }
    fn command(&mut self, line: &str, timeout: Duration) -> Result<String, String> {
        let message = format!("BOARD {} {line}", timeout.as_millis());
        let Reply::Board(line) = self.exchange(&message, timeout)? else {
            return Err(BAD_MESSAGE.into());
        };
        Ok(line)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn replies_do_not_confuse_binary_frame_data_with_acknowledgments() {
        let mut input = Cursor::new(
            b"READY\nFRAME 10 4\nO\nK\nACK OK connected=1 encrypted=1 hidsub=1 down=0\n",
        );
        assert!(matches!(response(&mut input), Ok(Reply::Ready)));
        assert!(matches!(response(&mut input), Ok(Reply::Frame(bytes,10)) if bytes == b"O\nK\n"));
        assert!(
            matches!(response(&mut input), Ok(Reply::Board(line)) if line == "OK connected=1 encrypted=1 hidsub=1 down=0")
        );
    }

    #[test]
    fn incomplete_or_oversized_messages_fail_without_dumping_raw_bytes() {
        for message in [
            "FRAME 5 0\n",
            "FRAME 7 16777217\n",
            "FRAME 4 2\nx",
            "FRAME -1 1\nx",
            "FRAME 7 1 invalid\nx",
            "ACK OK",
            "ACK ERR private\n",
            "ACK OK\rSTAT\n",
            "ERROR\n",
            "",
        ] {
            assert!(response(&mut Cursor::new(message)).is_err(), "{message}");
        }
    }

    #[test]
    fn a_stalled_bridge_has_a_hard_deadline() {
        let (_tx, rx) = std::sync::mpsc::sync_channel(1);
        assert!(receive(&rx, Duration::from_millis(1)).is_err());
    }

    #[test]
    fn python_wire_with_injected_devices_handles_frames_taps_and_swipes() {
        let mut process = python();
        let driver =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake_transport.py");
        process.args(["-I", "-B", "-u"]).arg(driver);
        let mut bridge = Bridge::spawn(process).unwrap();
        let deadline = Duration::from_secs(5);
        let settings = r#"{"frameUrl":"http://frames.invalid","serialPort":"COM9999"}"#;
        assert!(matches!(
            bridge.exchange(settings, deadline),
            Ok(Reply::Ready)
        ));
        assert_eq!(
            bridge.command("STAT", deadline).unwrap(),
            "OK connected=1 encrypted=1 hidsub=1 down=0"
        );
        assert_eq!(bridge.command("AVOID 120 150", deadline).unwrap(), "OK");
        let (jpeg, age) = bridge.frame().unwrap();
        assert_eq!(jpeg, b"\xff\xd8\xff\xd9");
        assert!(age >= 15);
        assert_eq!(bridge.command("TAP 20 30 50", deadline).unwrap(), "OK");
        assert_eq!(bridge.command("SWIPE 0 1 2 3 300", deadline).unwrap(), "OK");
        assert!(bridge.command("TAP 1 2 5000", deadline).is_err());
    }
}
