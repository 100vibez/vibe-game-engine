//! Threads that make blocks beside the frame.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

use glam::Vec3;

use super::block::Begun;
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

impl Job {
    fn begin(&self) -> Begun<'_> {
        Begun::new(self.place, &self.occluders, self.to_sun, self.detail)
    }

    fn make(&self) -> (u64, OpenBlock) {
        let block = OpenBlock::new(self.place, &self.occluders, self.to_sun, self.detail);
        (self.scene, block)
    }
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

/// Makes blocks on all cores while the caller waits, each core a part of a block at a time.
pub(super) fn make_at_once(jobs: &[Job]) -> Vec<(u64, OpenBlock)> {
    let begun: Vec<_> = jobs.iter().map(Job::begin).collect();
    let next = AtomicU32::new(0);
    let work = || {
        let mut made = Vec::new();
        loop {
            let number = next.fetch_add(1, Ordering::Relaxed);
            let Some(block) = begun.get((number / Begun::PARTS) as usize) else {
                return made;
            };
            made.push((number, block.part(number % Begun::PARTS)));
        }
    };
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let mut parts = std::thread::scope(|scope| {
        // Without another thread, this one makes them all.
        let help = |_| std::thread::Builder::new().spawn_scoped(scope, work).ok();
        let helpers: Vec<_> = (1..cores).filter_map(help).collect();
        let mut all = work();
        for helper in helpers {
            all.extend(helper.join().expect("a block is made without a panic"));
        }
        all
    });
    parts.sort_unstable_by_key(|(number, _)| *number);
    let mut parts = parts.into_iter().map(|(_, part)| part);
    let of_block = |block: &Begun<'_>| block.end(parts.by_ref().take(Begun::PARTS as usize));
    let blocks: Vec<_> = begun.iter().map(of_block).collect();
    jobs.iter().map(|job| job.scene).zip(blocks).collect()
}

/// The threads. They end when this is dropped.
pub(super) struct Makers {
    shared: Arc<Shared>,
    done: Receiver<(u64, OpenBlock)>,
    step: Option<f32>,
    credit: Mutex<f32>,
}

/// Threads for the blocks: a quarter of the cores, so that the frame and the game keep theirs.
fn count() -> usize {
    let cores = std::thread::available_parallelism().map_or(2, usize::from);
    (cores / 4).clamp(1, 4)
}

impl Makers {
    pub fn new() -> Self {
        let step = std::env::var("OPEN_SKY_STEP")
            .ok()
            .and_then(|n| n.parse::<f32>().ok());
        let mut makers = Self::with_threads(if step.is_some() { 0 } else { count() });
        makers.step = step;
        makers
    }

    /// With none, no block is ever done.
    pub(super) fn with_threads(count: usize) -> Self {
        let shared = Arc::<Shared>::default();
        let (send, done) = channel();
        for number in 0..count {
            let (shared, send) = (Arc::clone(&shared), send.clone());
            let thread = std::thread::Builder::new().name(format!("open sky {number}"));
            if let Err(error) = thread.spawn(move || work(&shared, &send)) {
                log::error!("No thread for the openness of the sky: {error}");
            }
        }
        Self {
            shared,
            done,
            step: None,
            credit: Mutex::new(0.0),
        }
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
        let mut made = Vec::new();
        if let Some(step) = self.step {
            let mut credit = self.credit.lock().unwrap();
            *credit = (*credit + step).min(step.max(1.0));
            while *credit >= 1.0 {
                let Some(job) = self.shared.waiting.lock().unwrap().jobs.pop() else {
                    break;
                };
                made.push(job.make());
                *credit -= 1.0;
            }
        }
        made.into_iter().chain(self.done.try_iter())
    }

    /// Waits for the next block. `None` if no thread could be started.
    #[cfg(test)]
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
        if done.send(job.make()).is_err() {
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

#[cfg(test)]
mod tests {
    use glam::IVec3;

    use super::*;
    use crate::sky_openness::Occluder;

    // REQ-RND-156, criterion 8
    #[test]
    fn req_rnd_156_blocks_that_all_cores_make_at_once_are_the_same() {
        let roof = [
            Vec3::new(-9.0, 6.0, -9.0),
            Vec3::new(9.0, 6.0, -9.0),
            Vec3::new(3.0, 5.0, 9.0),
        ];
        let roof = Occluder {
            corners: roof,
            cover: 1.0,
        };
        let occluders = Arc::new(Occluders::new([roof]));
        let job = |x: i32| Job {
            place: BlockPlace {
                number: IVec3::new(x, 0, 0),
                doubled: 1,
            },
            scene: 3,
            occluders: Arc::clone(&occluders),
            to_sun: Some(Vec3::Y),
            detail: Detail::Fine,
        };
        let jobs = [job(-1), job(0), job(1)];
        let alone: Vec<_> = jobs.iter().map(Job::make).collect();
        assert_eq!(make_at_once(&jobs), alone);
        assert_eq!(make_at_once(&[]), []);
    }
}
