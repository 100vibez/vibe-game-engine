//! Threads that make blocks beside the frame.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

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
    /// Whether the frame makes the blocks, and the threads leave them alone.
    is_paced: bool,
}

/// A stated number of blocks for each frame.
struct Pace {
    blocks: f32,
    /// What is left of it from the frames before: the part of a block.
    left: f32,
}

impl Pace {
    /// How many blocks the next frame makes, if as many are asked for.
    fn next(&mut self, asked: usize) -> usize {
        let sum = self.left + self.blocks;
        let count = (sum as usize).min(asked);
        // Frames that ask for nothing save up one block at the most.
        self.left = (sum - count as f32).min(1.0);
        count
    }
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
    pace: Option<Pace>,
}

/// Threads for the blocks: a quarter of the cores, so that the frame and the game keep theirs.
fn count() -> usize {
    let cores = std::thread::available_parallelism().map_or(2, usize::from);
    (cores / 4).clamp(1, 4)
}

impl Makers {
    pub fn new() -> Self {
        Self::with_threads(count())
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
            pace: None,
        }
    }

    /// Puts these jobs in the place of all that no thread has begun. The first is made first.
    pub fn ask(&self, mut jobs: Vec<Job>) {
        jobs.reverse();
        self.waiting().jobs = jobs;
        self.shared.more.notify_all();
    }

    /// Makes so many blocks in each frame, in the frame itself, and none on the threads. So a test
    /// has the same frames on every computer. `None` gives the blocks to the threads again.
    pub fn pace(&mut self, blocks: Option<f32>) {
        self.pace = blocks.map(|blocks| Pace { blocks, left: 0.0 });
        self.waiting().is_paced = blocks.is_some();
        self.shared.more.notify_all();
    }

    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        let waiting = self.shared.waiting.lock();
        waiting.expect("no maker panics with the jobs")
    }

    /// The blocks that are done, each with the state of the scene that it was made for.
    pub fn take(&mut self) -> Vec<(u64, OpenBlock)> {
        let mut done: Vec<_> = self.done.try_iter().collect();
        if let Some(mut pace) = self.pace.take() {
            let mut waiting = self.waiting();
            let from = waiting.jobs.len() - pace.next(waiting.jobs.len());
            let mut jobs = waiting.jobs.split_off(from);
            drop(waiting);
            // The next one stands last.
            jobs.reverse();
            done.extend(make_at_once(&jobs));
            self.pace = Some(pace);
        }
        done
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
        if !waiting.is_paced {
            if let Some(job) = waiting.jobs.pop() {
                return Some(job);
            }
        }
        waiting = shared.more.wait(waiting).ok()?;
    }
}

#[cfg(test)]
mod tests {
    use glam::IVec3;

    use super::*;
    use crate::sky_openness::Occluder;

    /// Three blocks beside one another under a roof.
    fn jobs() -> [Job; 3] {
        let roof = Occluder {
            corners: [
                Vec3::new(-9.0, 6.0, -9.0),
                Vec3::new(9.0, 6.0, -9.0),
                Vec3::new(3.0, 5.0, 9.0),
            ],
            cover: 1.0,
        };
        let occluders = Arc::new(Occluders::new([roof]));
        [-1, 0, 1].map(|x| Job {
            place: BlockPlace {
                number: IVec3::new(x, 0, 0),
                doubled: 1,
            },
            scene: 3,
            occluders: Arc::clone(&occluders),
            to_sun: Some(Vec3::Y),
            detail: Detail::Fine,
        })
    }

    // REQ-RND-156, criterion 5
    #[test]
    fn req_rnd_156_a_paced_frame_makes_the_stated_blocks_and_the_first_one_first() {
        let made = |blocks: f32| {
            let mut makers = Makers::with_threads(0);
            makers.pace(Some(blocks));
            makers.ask(jobs().to_vec());
            [(); 4].map(|()| makers.take())
        };
        let count = |blocks: f32| made(blocks).map(|frame| frame.len());
        assert_eq!(count(0.0), [0, 0, 0, 0]);
        assert_eq!(count(0.5), [0, 1, 0, 1]);
        assert_eq!(count(1.5), [1, 2, 0, 0]);
        assert_eq!(count(64.0), [3, 0, 0, 0]);
        let first = jobs()[0].make();
        assert_eq!(made(1.0)[0], [first]);
    }

    // REQ-RND-156, criterion 8
    #[test]
    fn req_rnd_156_blocks_that_all_cores_make_at_once_are_the_same() {
        let jobs = jobs();
        let alone: Vec<_> = jobs.iter().map(Job::make).collect();
        assert_eq!(make_at_once(&jobs), alone);
        assert_eq!(make_at_once(&[]), []);
    }
}
