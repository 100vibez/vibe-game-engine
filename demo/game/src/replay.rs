//! The checkpoints of a run of the demo, and the replay of a recording of a player in the
//! game itself (REQ-DEMO-018).
//!
//! [`Trace`] notes what a run reaches, scene after scene: each arrival, the buttons pressed,
//! what the player carries and stands on, the plates, doors, lever and lamps, the platforms,
//! the exits touched, the last switch and each change asked for. Each checkpoint has the step
//! of the run within its scene: the steps of a recording that it played since the scene was
//! handed over, or else the frames. The frames that wait for a load are counted apart, so a
//! slower read changes no step.
//!
//! `vibe-demo --replay <recording>` plays a recording from the start of the game, one step in
//! each frame, prints each checkpoint and ends when the recording ends, with the outcome.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use vibe_engine::core::{Clock, EndRequest};
use vibe_engine::ecs::{EventReader, Without};
use vibe_engine::input::{InputPlayer, InputRecording};
use vibe_engine::physics::CollisionStarted;
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneDocument;

use crate::change::TITLE;
use crate::components::{Door, LevelExit, Pickup, Player, PlayerState, PressurePlate};
use crate::{EndRequested, LampLit, LeverUsed, Mode, MovingPlatform, PlatformDeparted};

/// What a run reached.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Milestone {
    /// The scene was handed over and is shown.
    Arrived,
    /// A button of a menu was pressed.
    Pressed(String),
    /// The player picked this up.
    Carried(String),
    /// The player stood on this pickup or moving platform.
    StoodOn(String),
    /// Something lay on this plate.
    Plate(String),
    /// This door was open all the way.
    Opened(String),
    /// The player used this lever.
    Lever(String),
    /// This lamp came on.
    Lamp(String),
    /// A moving platform left this stop.
    Departed(String),
    /// The player entered this exit.
    Touched(String),
    /// The player used the last switch.
    Switch,
    /// A change to this destination was asked for.
    Left(String),
    /// The change to this destination failed.
    Failed(String),
}

/// A milestone, in its scene, at its step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    /// The scene, `Menu` for the title.
    pub scene: String,
    /// The step within the scene, counted from its arrival.
    pub step: u64,
    /// What was reached.
    pub milestone: Milestone,
}

/// The checkpoints of the run, and the frames that each change waited for its load. A
/// resource of every game of the demo.
#[derive(Debug, Default)]
pub struct Trace {
    /// The checkpoints, in the order reached.
    pub checkpoints: Vec<Checkpoint>,
    /// For each change, its destination and the frames that waited for it.
    pub waits: Vec<(String, u64)>,
    /// Print each checkpoint as it is reached, as the replay does.
    pub print: bool,
    mode: Mode,
    scene: String,
    since: u64,
    frames: u64,
}
vibe_engine::resource!(Trace);

impl Trace {
    /// The step of the run: the steps of the recording played, or the frames.
    fn step(&self, player: Option<&InputPlayer>) -> u64 {
        player.map_or(self.frames, InputPlayer::frames_played)
    }

    /// Notes a milestone of the scene shown, once in each visit for those that are not
    /// presses or changes.
    fn reach(&mut self, step: u64, milestone: Milestone) {
        let at = step.saturating_sub(self.since);
        let visit = self.checkpoints.iter().rev();
        let visit = visit.take_while(|checkpoint| checkpoint.milestone != Milestone::Arrived);
        let once = !matches!(milestone, Milestone::Pressed(_) | Milestone::Left(_));
        if once && visit.into_iter().any(|seen| seen.milestone == milestone) {
            return;
        }
        if self.print {
            println!("checkpoint {} {at} {milestone:?}", self.scene);
        }
        self.checkpoints.push(Checkpoint {
            scene: self.scene.clone(),
            step: at,
            milestone,
        });
    }
}

/// The name of the scene shown: `Menu` for the title, else the level that the demo changed
/// to, named by its file as a build names it too, or else the name in the scene.
fn scene_of(mode: Mode, changes: &crate::SceneChanges, document: Option<&SceneDocument>) -> String {
    if mode == Mode::Title {
        return TITLE.to_owned();
    }
    let level = changes.level().map(|level| level.name.clone());
    level.unwrap_or_else(|| document.map_or_else(String::new, |scene| scene.name.clone()))
}

/// What the scenes of the run do: arrivals, presses, the last switch, changes and failures.
type SceneEvents<'w, 's> = (
    EventReader<'w, 's, MenuPressed>,
    EventReader<'w, 's, EndRequested>,
);

/// Notes the arrivals, the presses, the last switch and the changes, last in `Update`.
pub(crate) fn trace_scenes(
    (mode, changes): (Res<Mode>, Res<crate::SceneChanges>),
    (document, player): (OptionalRes<SceneDocument>, OptionalRes<InputPlayer>),
    (mut pressed, mut switched): SceneEvents,
    mut trace: ResMut<Trace>,
) {
    trace.frames += 1;
    let step = trace.step(player.get());
    for press in pressed.read() {
        trace.reach(step, Milestone::Pressed(press.button.clone()));
    }
    if switched.read().count() > 0 {
        trace.reach(step, Milestone::Switch);
    }
    let (was, now) = (trace.mode, *mode);
    if was == now {
        if now == Mode::Loading {
            if let Some((_, frames)) = trace.waits.last_mut() {
                *frames += 1;
            }
        }
        return;
    }
    trace.mode = now;
    match now {
        Mode::Loading => {
            let to = changes
                .pending()
                .map_or_else(String::new, |to| to.name.clone());
            trace.reach(step, Milestone::Left(to.clone()));
            trace.waits.push((to, 0));
        }
        Mode::Failed => {
            let to = changes
                .failure()
                .map(|failure| failure.destination.name.clone());
            trace.reach(step, Milestone::Failed(to.unwrap_or_default()));
        }
        Mode::Title | Mode::Playing | Mode::Ending if was != Mode::Paused => {
            trace.since = step;
            trace.scene = scene_of(now, &changes, document.get());
            trace.reach(step, Milestone::Arrived);
        }
        _ => {}
    }
}

/// The things of a level that the trace looks at.
type Things<'w, 's> = (
    Query<'w, 's, (&'static PlayerState, &'static CharacterState), With<Player>>,
    Query<'w, 's, (&'static Name, &'static PressurePlate), Without<Staged>>,
    Query<'w, 's, (&'static Name, &'static Door), Without<Staged>>,
    Query<'w, 's, (Option<&'static Pickup>, Option<&'static MovingPlatform>)>,
);

/// What happened in the level: levers, lamps, platforms and contacts.
type LevelEvents<'w, 's> = (
    EventReader<'w, 's, LeverUsed>,
    EventReader<'w, 's, LampLit>,
    EventReader<'w, 's, PlatformDeparted>,
    EventReader<'w, 's, CollisionStarted>,
);

/// Notes what the player reaches in a level, before `trace_scenes` notes a change.
pub(crate) fn trace_levels(
    (mode, player): (Res<Mode>, OptionalRes<InputPlayer>),
    (players, plates, doors, standing): Things,
    (mut levers, mut lamps, mut departed, mut started): LevelEvents,
    (names, exits): (Query<&Name>, Query<(), With<LevelExit>>),
    mut trace: ResMut<Trace>,
) {
    // The frame of an arrival is the scene's from the next frame on, once trace_scenes ran.
    if *mode != trace.mode && *mode != Mode::Loading {
        return;
    }
    let step = trace.step(player.get());
    let name = |entity| {
        names
            .get(entity)
            .map_or_else(String::new, |n| n.as_str().to_owned())
    };
    let mut reached = Vec::new();
    for (state, character) in players.iter() {
        reached.extend(state.carrying.map(|e| Milestone::Carried(name(e))));
        let stands = |e: &Entity| {
            standing
                .get(*e)
                .is_some_and(|(a, b)| a.is_some() || b.is_some())
        };
        let ground = character.ground.filter(stands);
        reached.extend(ground.map(|e| Milestone::StoodOn(name(e))));
    }
    let plates = plates.iter().filter(|(_, plate)| plate.pressed);
    reached.extend(plates.map(|(n, _)| Milestone::Plate(n.as_str().to_owned())));
    let doors = doors.iter().filter(|(_, door)| door.open >= 1.0);
    reached.extend(doors.map(|(n, _)| Milestone::Opened(n.as_str().to_owned())));
    reached.extend(
        levers
            .read()
            .map(|used| Milestone::Lever(name(used.entity))),
    );
    reached.extend(lamps.read().map(|lit| Milestone::Lamp(name(lit.entity))));
    reached.extend(
        departed
            .read()
            .map(|left| Milestone::Departed(name(left.stop))),
    );
    for hit in started.read() {
        let pair = [(hit.entity_a, hit.entity_b), (hit.entity_b, hit.entity_a)];
        let entered = pair
            .iter()
            .find(|(exit, other)| exits.get(*exit).is_some() && players.get(*other).is_some());
        reached.extend(entered.map(|(exit, _)| Milestone::Touched(name(*exit))));
    }
    // The frame of an exit or the switch already shows the loading view.
    let level = matches!(*mode, Mode::Playing | Mode::Loading) && trace.scene != TITLE;
    if !level {
        reached.retain(|milestone| matches!(milestone, Milestone::Lamp(_)));
    }
    for milestone in reached {
        trace.reach(step, milestone);
    }
}

/// Whether the last replay of the program ended as it should: at its last step, on the title,
/// with no load failed.
static REPLAY_PASSED: AtomicBool = AtomicBool::new(false);

/// Whether the replay of the program ended on the title at its last step.
#[must_use]
pub fn replay_passed() -> bool {
    REPLAY_PASSED.load(Ordering::SeqCst)
}

/// The recording that the game plays from its start. A resource.
pub struct Replay(pub InputRecording);
vibe_engine::resource!(Replay);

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
/// for, each checkpoint printed, and the end of the game when it ends.
#[must_use]
pub fn replaying(game: Game, recording: InputRecording) -> Game {
    let trace = Trace {
        print: true,
        ..Trace::default()
    };
    game.resource(Clock::with_frames_of(recording.step()))
        .resource(trace)
        .resource(Replay(recording))
        .plugin(ReplayPlugin)
}

/// Plays the [`Replay`] from the start of the game and ends the game with it.
struct ReplayPlugin;

impl Plugin for ReplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_startup_system(start_replay);
        app.add_system(end_replay.after(trace_scenes));
    }

    fn name(&self) -> &'static str {
        "ReplayPlugin"
    }
}

/// Starts to play the recording, in the first frame.
fn start_replay(replay: Res<Replay>, mut player: ResMut<InputPlayer>) {
    player.play_with_loads(replay.0.clone());
}

/// Ends the game when the recording has ended or a load of it failed, with the outcome.
fn end_replay(
    mut player: ResMut<InputPlayer>,
    (mode, trace): (Res<Mode>, Res<Trace>),
    mut end: ResMut<EndRequest>,
) {
    if end.is_asked() {
        return;
    }
    let failure = player.loads().failure().map(str::to_owned);
    if !player.has_ended() && failure.is_none() {
        return;
    }
    let passed = failure.is_none() && *mode == Mode::Title;
    REPLAY_PASSED.store(passed, Ordering::SeqCst);
    let steps = player.frames_played();
    let outcome = if passed { "passed" } else { "failed" };
    println!(
        "replay {outcome}: {steps} steps, {} checkpoints, ended in {:?}{}",
        trace.checkpoints.len(),
        *mode,
        failure.map_or_else(String::new, |failure| format!(", load failed: {failure}"))
    );
    end.ask();
}

/// What the arguments of the program ask of a replay.
#[derive(Debug, Default, PartialEq)]
pub struct ReplayArguments {
    /// The recording that `--replay <file>` names.
    pub recording: Option<std::path::PathBuf>,
    /// `--no-window`: the replay runs the game without a window, drawing nothing.
    pub no_window: bool,
    /// The other arguments, in order.
    pub rest: Vec<std::ffi::OsString>,
}

/// Takes `--replay <file>` and `--no-window` out of the arguments of the program.
#[must_use]
pub fn replay_arguments(arguments: impl Iterator<Item = std::ffi::OsString>) -> ReplayArguments {
    let mut found = ReplayArguments::default();
    let mut arguments = arguments.peekable();
    while let Some(argument) = arguments.next() {
        if argument == "--replay" {
            found.recording = arguments.next().map(std::path::PathBuf::from);
        } else if argument == "--no-window" {
            found.no_window = true;
        } else {
            found.rest.push(argument);
        }
    }
    found
}

/// The longest that a replay without a window may take before it counts as failed.
const NO_WINDOW_LIMIT: std::time::Duration = std::time::Duration::from_secs(600);

/// Runs a game without a window until it asks to end: the frames of a replay, as fast as the
/// machine runs them, waiting a little in each frame that waits for a load.
pub fn run_without_window(game: Game) {
    let mut app = game.into_app();
    let start = std::time::Instant::now();
    while !app.world().resource::<EndRequest>().is_asked() {
        if start.elapsed() > NO_WINDOW_LIMIT {
            println!("replay failed: it did not end within {NO_WINDOW_LIMIT:?}");
            return;
        }
        if *app.world().resource::<Mode>() == Mode::Loading {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        app.update();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_demo_018_the_replay_is_asked_for_by_its_arguments() {
        let arguments = ["--replay", "a.json", "project", "--no-window"].map(Into::into);
        let found = replay_arguments(arguments.into_iter());
        assert_eq!(found.recording, Some("a.json".into()));
        assert!(found.no_window);
        assert_eq!(found.rest, ["project"]);
        let plain = replay_arguments(["project"].map(Into::into).into_iter());
        assert_eq!(plain.recording, None);
        assert!(!plain.no_window);
    }
}
