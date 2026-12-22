//! Runs the demo without a window, one fixed step in each frame, with input that a test
//! gives frame by frame as the window would report it.
//!
//! The input is a list of [`Act`]s, as a recording of the player would be: each frame gets
//! the reports of the keys, buttons and motion of the mouse of that frame, and nothing reads
//! the clock of the machine. A run records the input of its acts into an [`InputRecording`]
//! ([`Run::record`]), and plays one with the engine's `InputPlayer` ([`Run::play_recording`]).

#![allow(dead_code)] // Each test file uses a part of it.

pub mod acts;
pub mod ending;
pub mod gate;
pub mod manifest;
pub mod menu;

use vibe_demo::change::FIRST_LEVEL;
use vibe_demo::{
    game, game_at, project_folder, Destination, Door, Pickup, Player, PlayerState, PressurePlate,
    SceneChanges,
};
use vibe_engine::assets::project::Project;
use vibe_engine::core::{Clock, FixedTime, WindowReport};
use vibe_engine::input::{InputPlayer, InputRecorder, InputRecording};
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneDocument;

/// What the player does, in frames of one fixed step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    /// Nothing, for this many frames.
    Wait(u32),
    /// Holds a key down for this many frames, then lets it go.
    Hold(KeyCode, u32),
    /// Holds two keys down for this many frames, then lets them go.
    HoldBoth(KeyCode, KeyCode, u32),
    /// Presses a key in one frame and lets it go in the next.
    Tap(KeyCode),
    /// Holds `walk` for `frames` frames and presses `jump` in the frame `at` of them.
    WalkAndJump {
        /// The key that walks.
        walk: KeyCode,
        /// How many frames it is held.
        frames: u32,
        /// The frame, counted from 0, in which the jump key goes down.
        at: u32,
    },
    /// Moves the mouse in one frame, by units of the device: to the right and down.
    Mouse(f32, f32),
}

/// A turn of the view to the left by this many degrees, as a motion of the mouse.
#[must_use]
pub fn turn_left(degrees: f32) -> Act {
    Act::Mouse(-units(degrees), 0.0)
}

/// A turn of the view to the right by this many degrees.
#[must_use]
pub fn turn_right(degrees: f32) -> Act {
    Act::Mouse(units(degrees), 0.0)
}

/// A tilt of the view down by this many degrees.
#[must_use]
pub fn look_down(degrees: f32) -> Act {
    Act::Mouse(0.0, units(degrees))
}

/// A tilt of the view up by this many degrees.
#[must_use]
pub fn look_up(degrees: f32) -> Act {
    Act::Mouse(0.0, -units(degrees))
}

/// The units of the mouse that turn the view by this many degrees.
fn units(degrees: f32) -> f32 {
    degrees.to_radians() / vibe_demo::bindings::LOOK_SENSITIVITY
}

/// The demo, without a window.
pub struct Run {
    /// The app of the game.
    pub app: App,
    /// Whether a recording declares each change of scene as a load (REQ-INPUT-020), as
    /// it does by default, and [`Run::frame`] waits for each change. A route that ends with
    /// a change that fails records without, frame after frame.
    pub loads: bool,
}

impl Run {
    /// The demo started directly in the Courtyard, after its first frames: the scene is
    /// loaded and the demo plays it.
    #[must_use]
    pub fn start() -> Self {
        let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
        let courtyard = Destination::of_key(Some(&project), FIRST_LEVEL);
        Self::of(game_at(project, courtyard))
    }

    /// The demo on its project as a player starts it: on the title, after its first frames.
    #[must_use]
    pub fn title() -> Self {
        let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
        Self::of(game(project))
    }

    /// A run of this game after its first frames.
    #[must_use]
    pub fn of(game: Game) -> Self {
        let mut app = game.into_app();
        let step = app.world().resource::<FixedTime>().step();
        app.insert_resource(Clock::with_frames_of(step));
        let mut run = Self { app, loads: true };
        // The scene, then the state that the demo keeps, which it adds in the first frame.
        run.frames(2);
        run
    }

    /// Enter the Archive through the same file request that the exit makes.
    pub fn archive() -> Self {
        let mut run = Self::start();
        let file = run
            .app
            .world()
            .resource::<Project>()
            .scene_file("Scenes/Archive.vscene")
            .expect("content folder");
        run.app
            .world_mut()
            .resource_mut::<Scenes>()
            .change_to(SceneSource::File(file));
        run.frames(2);
        assert_eq!(run.scene(), "Archive");
        run
    }

    /// Runs one frame with these reports. A change of scene that is pending after it is
    /// waited for, frame after frame without input: the scene is read on a thread, and the
    /// acts go on once it is there, as the steps of a recording do (REQ-INPUT-020).
    pub fn frame(&mut self, reports: &[WindowReport]) {
        self.frame_alone(reports);
        let start = std::time::Instant::now();
        while self.loads
            && self
                .app
                .world()
                .resource::<SceneChanges>()
                .pending()
                .is_some()
        {
            assert!(
                start.elapsed().as_secs() < 10,
                "the change is still loading"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
            self.app.update();
        }
    }

    /// Runs one frame with these reports, and does not wait for a change of scene.
    pub fn frame_alone(&mut self, reports: &[WindowReport]) {
        for report in reports {
            self.app.world_mut().send_event(report.clone());
        }
        self.app.update();
    }

    /// Runs frames without input.
    pub fn frames(&mut self, count: u32) {
        for _ in 0..count {
            self.frame(&[]);
        }
    }

    /// Does what the player does, act after act.
    pub fn play(&mut self, acts: &[Act]) {
        for act in acts {
            self.act(*act);
        }
    }

    /// Does the acts while the engine's `InputRecorder` records, and gives the recording: one
    /// frame for each frame that the acts ran.
    pub fn record(&mut self, acts: &[Act]) -> InputRecording {
        let loads = self.loads;
        let mut recorder = self.app.world_mut().resource_mut::<InputRecorder>();
        if loads {
            recorder.start_with_loads();
        } else {
            recorder.start();
        }
        self.play(acts);
        self.app.world_mut().resource_mut::<InputRecorder>().stop()
    }

    /// Plays a recording with the engine's `InputPlayer`, to its last frame. After each frame,
    /// `after` gets the run and the number of the frame of the recording that was played,
    /// counted from 0, once for each frame of the recording. Gives the reason when a load
    /// of the recording failed, which stops it (REQ-INPUT-020).
    pub fn play_recording(
        &mut self,
        recording: InputRecording,
        mut after: impl FnMut(&mut Self, u64),
    ) -> Option<String> {
        let mut player = self.app.world_mut().resource_mut::<InputPlayer>();
        if self.loads {
            player.play_with_loads(recording);
        } else {
            player.play(recording);
        }
        let (mut before, start) = (0, std::time::Instant::now());
        loop {
            // The player waits for a load itself, frame after frame.
            assert!(
                start.elapsed().as_secs() < 60,
                "the recording is still playing"
            );
            if self
                .app
                .world()
                .resource::<SceneChanges>()
                .pending()
                .is_some()
            {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            self.frame_alone(&[]);
            let player = self.app.world().resource::<InputPlayer>();
            let (played, ended) = (player.frames_played(), player.has_ended());
            // A frame that waits, to start or for a load, plays no frame of the recording.
            if played > before {
                after(self, played - 1);
                before = played;
            }
            if ended {
                return None;
            }
            let mut player = self.app.world_mut().resource_mut::<InputPlayer>();
            if let Some(failure) = player.loads().failure() {
                return Some(failure.to_owned());
            }
        }
    }

    /// Does one act.
    pub fn act(&mut self, act: Act) {
        match act {
            Act::Wait(frames) => self.frames(frames),
            Act::Hold(key, frames) => self.hold(&[key], frames, None),
            Act::HoldBoth(first, second, frames) => self.hold(&[first, second], frames, None),
            Act::Tap(key) => self.hold(&[key], 1, None),
            Act::WalkAndJump { walk, frames, at } => self.hold(&[walk], frames, Some(at)),
            Act::Mouse(x, y) => self.frame(&[WindowReport::RawMotion { x, y }]),
        }
    }

    /// Holds keys for some frames, with a jump in one of them.
    fn hold(&mut self, keys: &[KeyCode], frames: u32, jump_at: Option<u32>) {
        let down = |key: &KeyCode, pressed| WindowReport::Key { key: *key, pressed };
        let press: Vec<WindowReport> = keys.iter().map(|key| down(key, true)).collect();
        let release: Vec<WindowReport> = keys.iter().map(|key| down(key, false)).collect();
        for frame in 0..frames {
            let mut reports = if frame == 0 {
                press.clone()
            } else {
                Vec::new()
            };
            if jump_at == Some(frame) {
                reports.push(down(&KeyCode::Space, true));
            }
            if jump_at.map(|at| at + 1) == Some(frame) {
                reports.push(down(&KeyCode::Space, false));
            }
            self.frame(&reports);
        }
        self.frame(&release);
    }

    /// The entity named so, in the scenes that are loaded.
    #[must_use]
    pub fn entity(&mut self, name: &str) -> Entity {
        let world = self.app.world_mut();
        let mut names = world.query::<(Entity, &Name)>();
        let found = names.iter(world).find(|(_, named)| named.as_str() == name);
        found
            .map(|(entity, _)| entity)
            .expect("the entity is in the scene")
    }

    /// The position of the entity named so.
    #[must_use]
    pub fn position(&mut self, name: &str) -> Vec3 {
        let entity = self.entity(name);
        self.app
            .world()
            .get::<Transform>(entity)
            .expect("a transform")
            .position
    }

    /// Puts the entity named so at a position, as a game puts a thing somewhere.
    pub fn put(&mut self, name: &str, position: Vec3) {
        let entity = self.entity(name);
        let world = self.app.world_mut();
        world
            .get_mut::<Transform>(entity)
            .expect("a transform")
            .position = position;
    }

    /// What the player does and holds.
    #[must_use]
    pub fn player(&mut self) -> PlayerState {
        let player = self.entity("Player");
        let world = self.app.world();
        assert!(
            world.get::<Player>(player).is_some(),
            "the player is a Player"
        );
        world
            .get::<PlayerState>(player)
            .cloned()
            .expect("the demo keeps its state")
    }

    /// What the player stands on and how it moves.
    #[must_use]
    pub fn character(&mut self) -> CharacterState {
        let player = self.entity("Player");
        let state = self.app.world().get::<CharacterState>(player).copied();
        state.expect("the player is a character")
    }

    /// Whether something is on the plate.
    #[must_use]
    pub fn plate_pressed(&mut self) -> bool {
        let plate = self.entity("Plate");
        let plate = self.app.world().get::<PressurePlate>(plate);
        plate.expect("the plate is a PressurePlate").pressed
    }

    /// How far the gate is open, from 0 to 1.
    #[must_use]
    pub fn gate_open(&mut self) -> f32 {
        let gate = self.entity("Gate");
        let door = self.app.world().get::<Door>(gate);
        door.expect("the gate is a Door").open
    }

    /// Whether the player carries the box.
    #[must_use]
    pub fn carries_the_box(&mut self) -> bool {
        let state = self.player();
        let the_box = self.entity("Box");
        assert!(self.app.world().get::<Pickup>(the_box).is_some());
        state.carrying == Some(the_box)
    }

    /// The name of the scene that was loaded last.
    #[must_use]
    pub fn scene(&self) -> String {
        let scene = self.app.world().get_resource::<SceneDocument>();
        scene.expect("a scene is loaded").name.clone()
    }
}

/// The third level without the earlier playthrough.
pub fn tower() -> SceneDocument {
    let path = std::path::Path::new(vibe_demo::PROJECT_FOLDER).join("Content/Scenes/Tower.vscene");
    SceneDocument::load(path).expect("Tower")
}

impl Run {
    /// Start a test scene with the real demo systems and the project's input bindings.
    pub fn from_scene(scene: SceneDocument) -> Self {
        let project = Project::open(&project_folder(std::iter::empty())).expect("demo");
        let level = Destination {
            name: scene.name.clone(),
            source: SceneSource::Document(scene),
            title: false,
        };
        let mut app = game_at(project, level).into_app();
        let step = app.world().resource::<FixedTime>().step();
        app.insert_resource(Clock::with_frames_of(step));
        Self { app, loads: true }
    }
}
