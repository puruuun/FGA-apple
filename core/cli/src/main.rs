#![forbid(unsafe_code)]

mod bridge;
mod config;
mod engine;
mod images;
mod live;
mod port;
mod recording;
mod replay;
mod screen_guard;
mod session;

use recording::Recording;
use scripts::entrypoints::auto_battle::ExitReason;
use scripts::enums::game_server_enum::GameServers;
use std::rc::Rc;

use config::FileConfig;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "\
Usage:
  cli --version
  cli check <config.json> [--fga=FILE]
  cli inspect <recording>
  cli replay <recording> --config=FILE [--assets=DIR] [--data=DIR]
  cli battle <config.json> --host=FILE (--dry-run | --live)
             [--fga=FILE] [--assets=DIR] [--data=DIR] [--allow-refill=N]

check, inspect and replay are offline. Both battle modes read a frame server.
Only --live can send input. A live refill needs an explicit copper budget.";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let Some(args) = args.iter().map(|s| s.to_str()).collect::<Option<Vec<_>>>() else {
        eprintln!("Arguments must be valid Unicode.");
        return ExitCode::FAILURE;
    };
    match execute(&args) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

struct Options<'a>(Vec<&'a str>);

impl<'a> Options<'a> {
    fn flag(&mut self, name: &str) -> bool {
        if let Some(i) = self.0.iter().position(|s| *s == name) {
            self.0.remove(i);
            return true;
        }
        false
    }

    fn value(&mut self, name: &str) -> Result<Option<&'a str>, String> {
        let Some(i) = self
            .0
            .iter()
            .position(|s| s.split_once('=').is_some_and(|(k, _)| k == name))
        else {
            return Ok(None);
        };
        let (_, value) = self
            .0
            .remove(i)
            .split_once('=')
            .ok_or("expected an option value")?;
        if value.is_empty() {
            return Err(format!("empty value for {name}"));
        }
        Ok(Some(value))
    }

    fn finish(self) -> Result<(), String> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err("unknown or repeated option (see --help)".into())
        }
    }
}

fn execute(args: &[&str]) -> Result<String, String> {
    let (cmd, input, mut options) = match args {
        [] | ["--version"] => return Ok(env!("CARGO_PKG_VERSION").to_owned()),
        ["--help" | "-h"] => return Ok(USAGE.to_owned()),
        [cmd, input, rest @ ..] if !input.starts_with("--") => {
            (*cmd, Path::new(input), Options(rest.to_vec()))
        }
        _ => return Err(USAGE.to_owned()),
    };
    match cmd {
        "check" => {
            let export = options.value("--fga")?.map(Path::new);
            options.finish()?;
            let settings = FileConfig::load(input, export)?.decode()?;
            Ok(settings.summary(&settings.checked()?))
        }
        "battle" => session::battle(input, options, bridge::open),
        "inspect" => {
            options.finish()?;
            Ok(open_recording(input)?.summary())
        }
        "replay" => {
            let config = options
                .value("--config")?
                .ok_or("replay requires the original --config=FILE")?;
            let assets = assets_dir(&mut options)?;
            let data = Path::new(options.value("--data")?.unwrap_or("data"));
            options.finish()?;
            let recording = open_recording(input)?;
            let screen = recording.screen;
            let settings = FileConfig::load(Path::new(config), None)?
                .for_recording(&recording.game_server, &recording.battle_config)?
                .decode()?;
            let run = settings.checked()?;
            let replay = Rc::new(replay::Replay::new(recording)?);
            let exit = engine::run(replay.clone(), &settings.prefs, run, screen, assets, data)?;
            let reason = exit_name(&exit.reason);
            let runs = settings.prefs.completed_runs().unwrap_or(0);
            let matched = replay.finish(reason, runs).map_err(|failure| {
                if let ExitReason::Unexpected(detail) = &exit.reason {
                    if detail.contains("JPEG") {
                        return format!("{failure} (JPEG decode or frame size error)");
                    }
                    if detail.contains("template") || detail.contains("asset") {
                        return format!("{failure} (template error)");
                    }
                }
                failure
            })?;
            Ok(format!("matched={matched} exit={reason} runs={runs}"))
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn assets_dir<'a>(options: &mut Options<'a>) -> Result<&'a Path, String> {
    if let Some(value) = options.value("--assets")? {
        return Ok(Path::new(value));
    }
    let root = Path::new("fga/app/src/main/assets");
    Ok(if root.is_dir() {
        root
    } else {
        Path::new("../fga/app/src/main/assets")
    })
}

fn open_recording(path: &Path) -> Result<Recording, String> {
    let recording = Recording::open(path)?;
    if GameServers::deserialize(&recording.game_server).is_none() {
        return Err("unknown recorded server".into());
    }
    if recording
        .fga_commit
        .as_ref()
        .is_some_and(|hash| hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("invalid recording source revision".into());
    }
    Ok(recording)
}

// Kotlin writes the simple class name. Messages may contain private settings.
fn exit_name(reason: &ExitReason) -> &'static str {
    match reason {
        ExitReason::Abort => "Abort",
        ExitReason::Unexpected(_) => "Unexpected",
        ExitReason::CEGet => "CEGet",
        ExitReason::FirstClearRewards => "FirstClearRewards",
        ExitReason::InventoryFull => "InventoryFull",
        ExitReason::PodUseConfirmation => "PodUseConfirmation",
        ExitReason::SupportNotFromRun => "SupportNotFromRun",
        ExitReason::LimitRuns(_) => "LimitRuns",
        ExitReason::DirectCardsUnavailable(_) => "DirectCardsUnavailable",
        ExitReason::SkillCommandParseError(_) => "SkillCommandParseError",
        ExitReason::CardPriorityParseError(_) => "CardPriorityParseError",
        ExitReason::StopAfterThisRun => "StopAfterThisRun",
        ExitReason::OutOfCommandSpells => "OutOfCommandSpells",
        ExitReason::ShuffleUntilReturnFailed => "ShuffleUntilReturnFailed",
        ExitReason::ShuffleUntilUnmet { .. } => "ShuffleUntilUnmet",
        ExitReason::UnsupportedSetting(_) => "UnsupportedSetting",
        ExitReason::TurnLimitRetreatStreak(_) => "TurnLimitRetreatStreak",
        ExitReason::SupportSelectionManual => "SupportSelectionManual",
        ExitReason::SupportSelectionPreferredNotSet => "SupportSelectionPreferredNotSet",
        ExitReason::APRanOut => "APRanOut",
        ExitReason::WithdrawDisabled => "WithdrawDisabled",
        ExitReason::LimitCEs(_) => "LimitCEs",
    }
}
