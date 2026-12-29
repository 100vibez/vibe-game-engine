//! Threads that make blocks beside the frame.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

use glam::Vec3;

use super::{BlockPlace, Detail, Occluders, OpenBlock};

/// A block to make, and the state of the scene that it is for.
#[derive(Clone)]
pub(super) struct Job {
    pub place: BlockPlace,
    pub scene: u64,
    pub occluders: Arc<Occluders>,
    pub to_sun: Option<Vec3>,
    pub detail: Detail,
}

/// What the threads share with the frame.
#[derive(Default)]
struct Shared {
    /// The jobs that no thread has begun, the next one last.
    waiting: Mutex<Waiting>,
    more: Condvar,
}

#[derive(Default)]
struct Waiting {
    jobs: Vec<Job>,
    is_over: bool,
}

/// The threads. They end when this is dropped.
pub(super) struct Makers {
    shared: Arc<Shared>,
    done: Receiver<(u64, OpenBlock)>,
}

/// Threads for the blocks: a quarter of the cores, so that the frame and the game keep theirs.
fn count() -> usize {
    let cores = std::thread::available_parallelism().map_or(2, usize::from);
    (cores / 4).clamp(1, 4)
}

impl Makers {
    pub fn new() -> Self {
        let shared = Arc::<Shared>::default();
        let (send, done) = channel();
        for number in 0..count() {
            let (shared, send) = (Arc::clone(&shared), send.clone());
            let thread = std::thread::Builder::new().name(format!("open sky {number}"));
            if let Err(error) = thread.spawn(move || work(&shared, &send)) {
                log::error!("No thread for the openness of the sky: {error}");
            }
        }
        Self { shared, done }
    }

    /// Puts these jobs in the place of all that no thread has begun. The first is made first.
    pub fn ask(&self, mut jobs: Vec<Job>) {
        jobs.reverse();
        self.shared
            .waiting
            .lock()
            .expect("no maker panics with the jobs")
            .jobs = jobs;
        self.shared.more.notify_all();
    }

    /// The blocks that are done, each with the state of the scene that it was made for.
    pub fn take(&self) -> impl Iterator<Item = (u64, OpenBlock)> + '_ {
        self.done.try_iter()
    }

    /// Waits for the next block. `None` if no thread could be started.
    pub fn wait(&self) -> Option<(u64, OpenBlock)> {
        self.done.recv().ok()
    }
}

impl Drop for Makers {
    fn drop(&mut self) {
        if let Ok(mut waiting) = self.shared.waiting.lock() {
            waiting.is_over = true;
            waiting.jobs.clear();
        }
        self.shared.more.notify_all();
    }
}

fn work(shared: &Shared, done: &Sender<(u64, OpenBlock)>) {
    while let Some(job) = next(shared) {
        let block = OpenBlock::new(job.place, &job.occluders, job.to_sun, job.detail);
        if done.send((job.scene, block)).is_err() {
            return;
        }
    }
}

/// Waits for a job. `None` at the end.
fn next(shared: &Shared) -> Option<Job> {
    let mut waiting = shared.waiting.lock().ok()?;
    loop {
        if waiting.is_over {
            return None;
        }
        if let Some(job) = waiting.jobs.pop() {
            return Some(job);
        }
        waiting = shared.more.wait(waiting).ok()?;
    }
}
