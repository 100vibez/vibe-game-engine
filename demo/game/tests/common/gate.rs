//! A gate for the reads of files, an `AssetReader` that holds a read whose path has a name
//! in it until the test releases it, or fails it (ADR-0166, decision 6), and the steps of a
//! run through a change of scene that it holds (REQ-DEMO-005).

use std::io;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use vibe_demo::{Destination, Mode, SceneChanges};
use vibe_engine::assets::AssetReader;
use vibe_engine::core::Name;
use vibe_engine::ecs::{Entity, Mut, Without};
use vibe_engine::input::CursorGrab;
use vibe_engine::prelude::*;
use vibe_engine::scene::EntityIdMap;

use super::menu::{focused, mode, shows, with_screen};
use super::Run;
use vibe_demo::menus::QUIT;

pub const COURTYARD: &str = "Courtyard.vscene";

/// A picture that only the gate has: a read of a path with this name in it gives [`PNG`].
pub const HELD_PICTURE: &str = "held.png";

/// A picture of one pixel.
const PNG: [u8; 70] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xdf, 0xe0, 0xf0,
    0x1f, 0x00, 0x07, 0x00, 0x02, 0xbf, 0x2b, 0xd7, 0xc7, 0xe2, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// What the gate does with the reads of scene files.
#[derive(Default)]
pub struct Gate {
    /// A read whose path has this in it waits.
    pub held: Option<&'static str>,
    /// A read whose path has this in it fails.
    pub failing: Option<&'static str>,
    /// Each read: its path and the name of its thread.
    pub reads: Vec<(String, String)>,
    /// How long each read of a scene takes.
    pub delay: Option<Duration>,
    /// The bytes given for the file of this name instead of its own.
    pub swap: Option<(&'static str, Vec<u8>)>,
}

#[derive(Clone, Default)]
pub struct Gated(Arc<(Mutex<Gate>, Condvar)>);

impl Gated {
    pub fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let shown = path.to_string_lossy().replace('\\', "/");
        let (lock, wake) = &*self.0;
        let mut gate = lock.lock().expect("the gate");
        let thread = std::thread::current().name().unwrap_or_default().to_owned();
        gate.reads.push((shown.clone(), thread));
        let start = Instant::now();
        while gate.held.is_some_and(|held| shown.contains(held)) {
            if start.elapsed() > Duration::from_secs(10) {
                return Err(io::Error::other("the gate was never opened"));
            }
            let wait = wake.wait_timeout(gate, Duration::from_millis(50));
            gate = wait.expect("the gate").0;
        }
        if gate.failing.is_some_and(|failing| shown.contains(failing)) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "taken away by the test",
            ));
        }
        let swap = gate.swap.as_ref().filter(|(name, _)| shown.contains(name));
        let swap = swap.map(|(_, bytes)| bytes.clone());
        let delay = gate.delay.filter(|_| shown.ends_with(".vscene"));
        drop(gate);
        if let Some(delay) = delay {
            std::thread::sleep(delay);
        }
        if let Some(bytes) = swap {
            return Ok(bytes);
        }
        if shown.contains(HELD_PICTURE) {
            return Ok(PNG.to_vec());
        }
        std::fs::read(path)
    }

    pub fn set(&self, change: impl FnOnce(&mut Gate)) {
        change(&mut self.0 .0.lock().expect("the gate"));
        self.0 .1.notify_all();
    }

    pub fn reads_of(&self, name: &str) -> Vec<String> {
        let gate = self.0 .0.lock().expect("the gate");
        let reads = gate.reads.iter().filter(|(path, _)| path.contains(name));
        reads.map(|(_, thread)| thread.clone()).collect()
    }
}

/// A run with a screen for the mouse, whose files are read through a gate.
pub fn gated(run: Run) -> (Run, Gated) {
    let mut run = with_screen(run);
    run.loads = false;
    let gate = Gated::default();
    let reader = gate.clone();
    run.app
        .insert_resource(AssetReader::new(move |path| reader.read(path)));
    (run, gate)
}

/// The active entities of a name that play: not staged for a change.
pub fn playing(run: &mut Run, name: &str) -> usize {
    let world = run.app.world_mut();
    let mut query = world.query_filtered::<(Entity, &Name), Without<Staged>>();
    let named: Vec<Entity> = query
        .iter(world)
        .filter(|(_, named)| named.0 == name)
        .map(|(entity, _)| entity)
        .collect();
    named.into_iter().filter(|e| world.is_active(*e)).count()
}

/// Frames while the destination is held: the old scene plays alone, the loading view has
/// the focus on Quit, and the cursor is free.
pub fn while_held(run: &mut Run, scene: &str, frames: usize) {
    for _ in 0..frames {
        run.frame(&[]);
        std::thread::sleep(Duration::from_millis(1));
        assert_eq!(mode(run), Mode::Loading);
        assert_eq!(shows(run), scene, "the old scene is still there");
        assert_eq!(focused(run, Mode::Loading), QUIT);
        assert!(!run.app.world().resource::<CursorGrab>().is_grabbed());
    }
}

/// Runs frames until the change is over, checking in each that no frame has two players.
pub fn settle_alone(run: &mut Run) {
    let start = Instant::now();
    while mode(run) == Mode::Loading {
        assert!(
            start.elapsed().as_secs() < 10,
            "the change is still loading"
        );
        assert!(playing(run, "Player") <= 1, "two levels at once");
        run.frame(&[]);
        std::thread::sleep(Duration::from_millis(1));
    }
    run.frame(&[]);
}

/// The same place of the player, but for the capsule settling on the ground in its first
/// steps, which a run that starts in another frame takes at another time.
pub fn near(at: Vec3, expected: Vec3) -> bool {
    (at - expected).length() < 0.01
}

/// The ids of the entities of the scenes, sorted.
pub fn ids(run: &Run) -> Vec<String> {
    let map = run.app.world().resource::<EntityIdMap>();
    let mut ids: Vec<String> = map.iter().map(|(id, _)| id.to_string()).collect();
    ids.sort();
    ids
}

/// Asks for a change to `destination` as a button of the demo does.
pub fn change_to(run: &mut Run, destination: Destination) {
    let world = run.app.world_mut();
    let mut changes = world
        .remove_resource::<SceneChanges>()
        .expect("the changes");
    world.resource_scope(|world, mut scenes: Mut<Scenes>| {
        let mut mode = world.resource_mut::<Mode>();
        changes.request(destination, &mut scenes, &mut mode);
    });
    world.insert_resource(changes);
}
