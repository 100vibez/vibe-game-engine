//! The thread that reads the parts of worlds from the pack of scenes (REQ-SCENE-039), and
//! the scenes that a game asked to be loaded in the background (REQ-SCENE-044).

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use crate::packed_scenes::PackedScenes;
use crate::scene::{Cell, CellOfWorld, RuntimeEntity, RuntimeScene, SceneError, SceneSpawner};
use crate::scene_pack::PackedWorld;
use crate::scene_settings::carriers_of_settings;

/// One read that was given to the thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct ReadId(u64);

/// What the thread is asked to read.
pub(super) enum What {
    /// The header and the always loaded part of the world with this path.
    World(PathBuf),
    /// What a cell of the world with this name has of no layer, or of the layer at a
    /// place among the layers of the header.
    Cell(String, Option<u32>, Cell),
    /// The scene with this name in the pack, which is not a world.
    Scene(PathBuf),
}

/// What the thread has read. A part and a scene come divided into their units.
pub(super) enum Read {
    World(Result<ReadWorld, SceneError>),
    Cell(Result<Vec<Vec<RuntimeEntity>>, SceneError>),
    Scene(Result<ReadScene, SceneError>),
}

/// A scene that is not a world, as the thread gives it on.
pub(super) struct ReadScene {
    /// The units of the scene.
    pub units: Vec<Vec<RuntimeEntity>>,
    /// The entities of the scene that carry a setting of the scene.
    pub settings: Vec<RuntimeEntity>,
}

/// A world as the thread gives it on.
pub(super) struct ReadWorld {
    /// The name of the world in the pack.
    pub name: String,
    /// The names of the layers, in the order of the header.
    pub layers: Vec<String>,
    /// The cells of the header: for each cell, its content of no layer and that of each
    /// layer apart.
    pub cells: Vec<CellOfWorld>,
    /// The units of the always loaded part.
    pub always_loaded: Vec<Vec<RuntimeEntity>>,
    /// The entities of the always loaded part that carry a setting of the scene.
    pub settings: Vec<RuntimeEntity>,
}

struct Job {
    id: ReadId,
    pack: Arc<PackedScenes>,
    what: What,
}

/// The thread, and the two ways to it.
struct Thread {
    jobs: Sender<Job>,
    done: Mutex<Receiver<(ReadId, Read)>>,
}

/// Reads parts of worlds, and scenes, off the main thread: the bytes are read from the
/// pack, expanded, checked against their hash and decoded there.
///
/// It is one thread, so the reads are finished in the order in which they were asked for.
#[derive(Default)]
pub(super) struct Reader {
    next: u64,
    thread: Option<Thread>,
    /// What was read here, because there is no thread.
    read_here: VecDeque<(ReadId, Read)>,
}

impl Reader {
    /// Gives a read to the thread. Without a thread, it is done here.
    pub fn send(&mut self, pack: &Arc<PackedScenes>, what: What) -> ReadId {
        self.next += 1;
        let id = ReadId(self.next);
        let pack = Arc::clone(pack);
        let thread = self.thread.get_or_insert_with(start_thread);
        if let Err(mpsc::SendError(job)) = thread.jobs.send(Job { id, pack, what }) {
            self.read_here.push_back(work(job));
        }
        id
    }

    /// What was read since the last time, in the order in which it was asked for.
    pub fn finished(&mut self) -> Vec<(ReadId, Read)> {
        let mut finished: Vec<(ReadId, Read)> = self.read_here.drain(..).collect();
        let done = self
            .thread
            .as_ref()
            .and_then(|thread| thread.done.lock().ok());
        if let Some(done) = done {
            finished.extend(std::iter::from_fn(|| done.try_recv().ok()));
        }
        finished
    }
}

fn read(pack: &PackedScenes, what: &What) -> Read {
    match what {
        What::World(path) => Read::World(pack.world(path).and_then(divided)),
        What::Cell(world, layer, cell) => {
            let part = pack.cell(world, *layer, *cell);
            Read::Cell(part.and_then(RuntimeScene::into_units))
        }
        What::Scene(name) => Read::Scene(pack.scene(name).and_then(in_units)),
    }
}

/// Checks a scene as it is checked before it is spawned whole, and divides it.
fn in_units(scene: RuntimeScene) -> Result<ReadScene, SceneError> {
    SceneSpawner::check_runtime(&scene)?;
    let settings = carriers_of_settings(&scene);
    Ok(ReadScene {
        units: scene.into_units()?,
        settings,
    })
}

fn divided(world: PackedWorld) -> Result<ReadWorld, SceneError> {
    let settings = carriers_of_settings(&world.always_loaded);
    Ok(ReadWorld {
        name: world.name,
        layers: world.header.layers,
        cells: world.header.cells,
        always_loaded: world.always_loaded.into_units()?,
        settings,
    })
}

/// Does one read. A read that panics costs one part, and not the thread.
fn work(job: Job) -> (ReadId, Read) {
    let done = catch_unwind(AssertUnwindSafe(|| read(&job.pack, &job.what)));
    let done = done.unwrap_or_else(|_| {
        let stopped = SceneError::RuntimeScene("its reader stopped with a panic".to_owned());
        match job.what {
            What::World(_) => Read::World(Err(stopped)),
            What::Cell(..) => Read::Cell(Err(stopped)),
            What::Scene(_) => Read::Scene(Err(stopped)),
        }
    });
    (job.id, done)
}

/// Starts the thread. It ends when the reader is dropped.
fn start_thread() -> Thread {
    let (jobs, waiting) = mpsc::channel::<Job>();
    let (finished, done) = mpsc::channel();
    let run = move || {
        while let Ok(job) = waiting.recv() {
            if finished.send(work(job)).is_err() {
                return;
            }
        }
    };
    let thread = std::thread::Builder::new().name("vibe-worlds".to_owned());
    if let Err(error) = thread.spawn(run) {
        log::warn!("The thread that reads worlds could not be started: {error}");
    }
    Thread {
        jobs,
        done: Mutex::new(done),
    }
}
