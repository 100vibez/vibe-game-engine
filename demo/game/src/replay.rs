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
//! The trace notes the pages of the credits that the End shows, too ([`Trace::pages`]), so that
//! a run can check them against the manifest of the content (REQ-DEMO-017, criterion 2).
//!
//! `vibe-demo --replay <recording>` plays a recording from the start of the game, one step in
//! each frame, prints each checkpoint and ends when the recording ends, with the outcome
//! ([`replaying`], [`replay_arguments`]).

mod program;

pub use program::*;

use vibe_engine::ecs::{EventReader, Without};
use vibe_engine::input::InputPlayer;
use vibe_engine::physics::CollisionStarted;
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneDocument;

use crate::change::TITLE;
use crate::components::{Door, LevelExit, Pickup, Player, PlayerState, PressurePlate};
use crate::credits::{shown, Credits};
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
    /// The pages of the credits that the End showed, in the order shown.
    pub pages: Vec<String>,
    /// Print each checkpoint and page as it is reached, as the replay does.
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

/// Notes each page of the credits that the End shows, when it changes.
pub(crate) fn trace_pages(
    mode: Res<Mode>,
    menus: Query<&Menu, (With<Credits>, Without<Staged>)>,
    mut trace: ResMut<Trace>,
) {
    if *mode != Mode::Ending {
        return;
    }
    for page in menus.iter().filter_map(shown) {
        if trace.pages.last().map(String::as_str) == Some(page) {
            continue;
        }
        if trace.print {
            let line = serde_json::to_string(page).expect("a text is written as JSON");
            println!("credits {line}");
        }
        trace.pages.push(page.to_owned());
    }
}
