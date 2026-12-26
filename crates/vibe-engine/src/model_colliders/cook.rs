//! The thread that cooks the shapes of colliders made from models (REQ-PHYS-028).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use vibe_assets::{AssetId, Model, StoreVersion};
use vibe_physics::{CookedShape, MeshOfModel};

use super::geometry;

/// What a cooked shape is made of: the model, the mesh, and whether it is the convex hull.
/// The entities with the same key share one shape.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Key {
    pub model: AssetId,
    pub mesh: Option<MeshOfModel>,
    pub convex: bool,
}

/// A shape to cook, with the data of the model. The data is shared with the store of
/// models, not copied.
pub(super) struct Job {
    pub key: Key,
    /// What `Assets::outdated` of the models answered when the data was taken.
    pub seen: StoreVersion,
    pub model: Arc<Model>,
}

/// A shape that was cooked, or why it could not be.
pub(super) struct Done {
    pub key: Key,
    /// That of the [`Job`].
    pub seen: StoreVersion,
    pub result: Result<CookedShape, String>,
}

/// The thread and the two ways to it. It ends when the jobs are dropped.
struct Thread {
    jobs: Sender<Job>,
    done: Mutex<Receiver<Done>>,
}

/// Cooks shapes on a thread of its own. Without a thread, a shape is cooked when it is
/// sent.
#[derive(Default)]
pub(super) struct Cooks {
    thread: Option<Thread>,
    /// Jobs that were sent and did not come back yet.
    pending: usize,
}

impl Cooks {
    /// Gives a job to the thread. Returns the shape when there is no thread and it was
    /// cooked here.
    pub fn send(&mut self, job: Job) -> Option<Done> {
        let thread = self.thread.get_or_insert_with(start);
        match thread.jobs.send(job) {
            Ok(()) => {
                self.pending += 1;
                None
            }
            Err(mpsc::SendError(job)) => Some(work(job)),
        }
    }

    /// The number of jobs that the thread has not finished.
    pub fn pending(&self) -> usize {
        self.pending
    }

    /// The shapes that the thread finished since the last call.
    pub fn finished(&mut self) -> Vec<Done> {
        let mut finished = Vec::new();
        let Some(thread) = &self.thread else {
            return finished;
        };
        let Ok(done) = thread.done.lock() else {
            return finished;
        };
        while let Ok(done) = done.try_recv() {
            finished.push(done);
        }
        self.pending = self.pending.saturating_sub(finished.len());
        finished
    }
}

/// Cooks a shape. A panic costs that shape, and not the thread.
fn work(job: Job) -> Done {
    let Job { key, seen, model } = job;
    let cooking = || geometry::cook_model_collider(&model, key.mesh.as_ref(), key.convex);
    let result = catch_unwind(AssertUnwindSafe(cooking));
    Done {
        key,
        seen,
        result: result.unwrap_or_else(|_| Err("cooking stopped with a panic".to_owned())),
    }
}

/// Starts the thread. When it cannot be started, the way to it is closed, and each shape is
/// cooked when it is sent.
fn start() -> Thread {
    let (jobs, waiting) = mpsc::channel::<Job>();
    let (finished, done) = mpsc::channel();
    let run = move || {
        while let Ok(job) = waiting.recv() {
            if finished.send(work(job)).is_err() {
                return;
            }
        }
    };
    let thread = std::thread::Builder::new().name("vibe-colliders".to_owned());
    if let Err(err) = thread.spawn(run) {
        log::warn!("The thread that cooks colliders could not be started: {err}");
    }
    Thread {
        jobs,
        done: Mutex::new(done),
    }
}
