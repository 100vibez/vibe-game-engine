//! The replay of a recording by the program (REQ-DEMO-018):
//! `vibe-demo --replay <recording> [--no-window]`.
//!
//! The game plays the recording from its start, one step in each frame, waits for its loads,
//! prints each checkpoint and each page of the credits, and ends when the recording ends, a
//! load of it fails, or it has taken longer than its limit of time: in a window or without
//! one alike. The last line printed is the outcome, and the exit code of the program says it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use vibe_engine::core::{Clock, EndRequest};
use vibe_engine::input::{InputPlayer, InputRecording};
use vibe_engine::prelude::*;

use super::{trace_pages, trace_scenes, Trace};
use crate::Mode;

/// The longest that a replay may take, by the clock of the machine, before it ends as failed:
/// a read that never completes ends the replay instead of keeping the loading view up.
pub const REPLAY_LIMIT: Duration = Duration::from_secs(600);

/// Whether the last replay of the program ended as it should: at its last step, on the title,
/// with no load failed, within its limit of time.
static REPLAY_PASSED: AtomicBool = AtomicBool::new(false);

/// Whether the replay of the program ended on the title at its last step.
#[must_use]
pub fn replay_passed() -> bool {
    REPLAY_PASSED.load(Ordering::SeqCst)
}

/// The recording that the game plays from its start, with its limit of time. A resource.
pub struct Replay {
    /// The recording.
    pub recording: InputRecording,
    /// The longest that the replay may take.
    pub limit: Duration,
    started: Option<Instant>,
}
vibe_engine::resource!(Replay);

/// How a replay ended. A resource, set once when the replay ends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplayOutcome {
    /// Whether it ended on the title at its last step, with no load failed, in time.
    pub passed: Option<bool>,
    /// The line that says it, as the program prints it.
    pub line: String,
}
vibe_engine::resource!(ReplayOutcome);

/// The game, playing the recording in `file` from its start ([`replaying`]).
///
/// # Errors
///
/// When the recording cannot be read.
pub fn replaying_file(game: Game, file: &Path) -> Result<Game, String> {
    let recording = InputRecording::read_file(file).map_err(|error| error.to_string())?;
    Ok(replaying(game, recording))
}

/// The game, playing `recording` from its start: one step in each frame, its loads waited
/// for, each checkpoint printed, and the end of the game when it ends or takes longer than
/// [`REPLAY_LIMIT`].
#[must_use]
pub fn replaying(game: Game, recording: InputRecording) -> Game {
    replaying_within(game, recording, REPLAY_LIMIT)
}

/// The game, playing `recording` as [`replaying`] does, ended as failed after `limit`.
#[must_use]
pub fn replaying_within(game: Game, recording: InputRecording, limit: Duration) -> Game {
    let trace = Trace {
        print: true,
        ..Trace::default()
    };
    let replay = Replay {
        recording,
        limit,
        started: None,
    };
    game.resource(Clock::with_frames_of(replay.recording.step()))
        .resource(trace)
        .resource(replay)
        .resource(ReplayOutcome::default())
        .plugin(ReplayPlugin)
}

/// Plays the [`Replay`] from the start of the game and ends the game with it.
struct ReplayPlugin;

impl Plugin for ReplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_startup_system(start_replay);
        app.add_system(end_replay.after(trace_scenes).after(trace_pages));
    }

    fn name(&self) -> &'static str {
        "ReplayPlugin"
    }
}

/// Starts to play the recording, in the first frame, and its clock.
fn start_replay(mut replay: ResMut<Replay>, mut player: ResMut<InputPlayer>) {
    player.play_with_loads(replay.recording.clone());
    replay.started = Some(Instant::now());
}

/// Ends the game when the recording has ended, a load of it failed or its time is up, with
/// the outcome.
fn end_replay(
    (mut player, replay): (ResMut<InputPlayer>, Res<Replay>),
    (mode, trace): (Res<Mode>, Res<Trace>),
    (mut outcome, mut end): (ResMut<ReplayOutcome>, ResMut<EndRequest>),
) {
    if end.is_asked() || outcome.passed.is_some() {
        return;
    }
    let failure = player.loads().failure().map(str::to_owned);
    let late = replay
        .started
        .is_some_and(|started| started.elapsed() > replay.limit);
    if !player.has_ended() && failure.is_none() && !late {
        return;
    }
    let why = if late {
        format!(", not ended within {} s", replay.limit.as_secs_f32())
    } else if let Some(failure) = failure {
        format!(", load failed: {failure}")
    } else if *mode != Mode::Title {
        format!(", not on the title but in {}", trace.scene)
    } else {
        String::new()
    };
    let passed = why.is_empty();
    REPLAY_PASSED.store(passed, Ordering::SeqCst);
    let result = if passed { "passed" } else { "failed" };
    outcome.line = format!(
        "replay {result}: {} steps, {} checkpoints, ended in {:?}{why}",
        player.frames_played(),
        trace.checkpoints.len(),
        *mode,
    );
    outcome.passed = Some(passed);
    println!("{}", outcome.line);
    end.ask();
}

/// What the arguments of the program ask of a replay.
#[derive(Debug, Default, PartialEq)]
pub struct ReplayArguments {
    /// The recording that `--replay <file>` names.
    pub recording: Option<PathBuf>,
    /// `--no-window`: the replay runs the game without a window, drawing nothing.
    pub no_window: bool,
    /// The other arguments, in order.
    pub rest: Vec<std::ffi::OsString>,
}

/// How the program is asked for a replay, for its messages.
pub const REPLAY_USAGE: &str = "vibe-demo [<project>] [--replay <recording> [--no-window]]";

/// Takes `--replay <file>` and `--no-window` out of the arguments of the program.
///
/// # Errors
///
/// When `--replay` has no file after it, or `--no-window` comes without `--replay`.
pub fn replay_arguments(
    arguments: impl Iterator<Item = std::ffi::OsString>,
) -> Result<ReplayArguments, String> {
    let mut found = ReplayArguments::default();
    let mut arguments = arguments.peekable();
    while let Some(argument) = arguments.next() {
        if argument == "--replay" {
            let file = arguments.next_if(|file| !file.to_string_lossy().starts_with("--"));
            let Some(file) = file else {
                return Err("--replay needs the file of a recording after it".into());
            };
            found.recording = Some(PathBuf::from(file));
        } else if argument == "--no-window" {
            found.no_window = true;
        } else {
            found.rest.push(argument);
        }
    }
    if found.no_window && found.recording.is_none() {
        return Err("--no-window is for a replay: give --replay <recording> too".into());
    }
    Ok(found)
}

/// Runs a game without a window until it asks to end: the frames of a replay, as fast as the
/// machine runs them, waiting a little in each frame that waits for a load. The replay's own
/// limit of time ends it if it does not end by itself.
pub fn run_without_window(game: Game) {
    let mut app = game.into_app();
    while !app.world().resource::<EndRequest>().is_asked() {
        if *app.world().resource::<Mode>() == Mode::Loading {
            std::thread::sleep(Duration::from_millis(1));
        }
        app.update();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(arguments: &[&str]) -> Result<ReplayArguments, String> {
        replay_arguments(arguments.iter().map(Into::into))
    }

    #[test]
    fn req_demo_018_the_replay_is_asked_for_by_its_arguments() {
        let found = asked(&["--replay", "a.json", "project", "--no-window"]).expect("a replay");
        assert_eq!(found.recording, Some("a.json".into()));
        assert!(found.no_window);
        assert_eq!(found.rest, ["project"]);
        let plain = asked(&["project"]).expect("a game");
        assert_eq!(plain.recording, None);
        assert!(!plain.no_window);
    }

    #[test]
    fn req_demo_018_a_replay_without_its_file_is_refused() {
        let error = asked(&["--replay"]).expect_err("no file");
        assert_eq!(error, "--replay needs the file of a recording after it");
        let error = asked(&["project", "--replay", "--no-window"]).expect_err("no file");
        assert_eq!(error, "--replay needs the file of a recording after it");
        let error = asked(&["--no-window"]).expect_err("no replay");
        assert!(error.contains("--replay <recording>"), "{error}");
    }
}
