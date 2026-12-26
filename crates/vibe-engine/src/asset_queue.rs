//! The threads that read the files of assets, and what they have finished (REQ-ASSET-009).

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use vibe_assets::{AssetId, AssetReader, StoreVersion};

use crate::asset_loader::{read, Content, WithPictures};
use crate::asset_loading::Named;

/// The time that the engine may spend in one frame on taking finished assets into the stores.
///
/// The files of assets are read and decoded on other threads. Once in a frame, in the phase
/// `Derive`, the engine takes the assets that are finished, one after another, until this
/// time is used. It takes at least one, so with a budget of zero one asset becomes loaded in
/// each frame.
///
/// The default is 2 milliseconds. Putting an asset into its store takes far less, so the
/// default takes every asset that is finished. A game that wants its assets to appear one by
/// one sets a smaller budget:
///
/// ```
/// use std::time::Duration;
/// use vibe_engine::prelude::*;
///
/// let game = Game::new().resource(AssetBudget(Duration::ZERO));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetBudget(pub Duration);
vibe_core::resource!(AssetBudget);

impl Default for AssetBudget {
    fn default() -> Self {
        Self(Duration::from_millis(2))
    }
}

/// A file for a thread to read.
struct Job {
    named: Named,
    file: String,
    reader: AssetReader,
}

/// A file that a thread has read.
pub(crate) struct Done {
    pub named: Named,
    pub file: String,
    pub content: Result<Content, String>,
    /// For a picture that was loaded and that the renderer could not decode: what the store
    /// of pictures answered when the renderer said so ([`Assets::outdated`]). `None` for a
    /// file that was read.
    ///
    /// [`Assets::outdated`]: vibe_assets::Assets::outdated
    pub seen: Option<StoreVersion>,
}

/// The threads, and the two ways to them.
struct Threads {
    jobs: Sender<Job>,
    done: Mutex<Receiver<Done>>,
}

/// The assets whose files are being read, those that are read and wait to be taken, and the
/// copies that the renderer is making of loaded assets.
///
/// The engine keeps it. A game reads the counts, for example to show how far loading is.
#[derive(Default)]
pub struct AssetQueue {
    threads: Option<Threads>,
    /// Files that were given to the threads and did not come back yet.
    reading: usize,
    finished: VecDeque<Done>,
    /// Models and sheets that are read, with the pictures that they wait for.
    with_pictures: Vec<(AssetId, WithPictures, Vec<AssetId>)>,
    /// The time that the loading system used in this frame.
    spent: Duration,
    /// Copies that the renderer asked its threads for and has not taken yet.
    copying: usize,
}
vibe_core::resource!(AssetQueue);

impl AssetQueue {
    /// The number of files that the threads still read.
    #[must_use]
    pub fn reading(&self) -> usize {
        self.reading
    }

    /// The number of assets that are read and wait for the engine to take them. Asking
    /// collects what the threads have finished since the last time.
    pub fn finished(&mut self) -> usize {
        self.collect();
        self.finished.len()
    }

    /// The number of copies that the renderer is making of loaded assets: the textures of a
    /// picture, and the meshes of a model. Until its copy is made, a loaded asset is not in
    /// the picture.
    ///
    /// The renderer writes the count when it has drawn a frame. So a system in the phase
    /// `Update` reads the count of the frame before, which fits the states and the marks
    /// that it reads. A program without a window has no such copies, and the count is 0.
    #[must_use]
    pub fn copying(&self) -> usize {
        self.copying
    }

    /// Whether nothing is being read, nothing waits and no copy is being made.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        !self.is_loading() && self.copying == 0
    }

    /// Whether the loading system has work: a file is being read, or an asset waits.
    pub(crate) fn is_loading(&self) -> bool {
        self.reading > 0 || !self.finished.is_empty() || !self.with_pictures.is_empty()
    }

    /// The part of the budget that the loading system used in this frame. The renderer has
    /// the rest for its copies.
    pub(crate) fn spent(&self) -> Duration {
        self.spent
    }

    /// Notes the number of copies that the renderer is making.
    pub(crate) fn set_copying(&mut self, copying: usize) {
        self.copying = copying;
    }

    /// Notes the time that the loading system used in this frame.
    pub(crate) fn set_spent(&mut self, spent: Duration) {
        self.spent = spent;
    }

    /// Gives a file to the threads. Without a thread, the file is read here.
    pub(crate) fn send(&mut self, named: Named, file: String, reader: AssetReader) {
        let threads = self.threads.get_or_insert_with(start_threads);
        let job = Job {
            named,
            file,
            reader,
        };
        match threads.jobs.send(job) {
            Ok(()) => self.reading += 1,
            Err(mpsc::SendError(job)) => self.finished.push_back(work(job)),
        }
    }

    /// Takes a picture that was loaded and that the renderer could not decode. The loading
    /// system sets it to failed at its point of the next frame (REQ-ASSET-008), unless the
    /// picture has other data by then than while its store answered `seen`
    /// (REQ-ASSET-030).
    pub(crate) fn fail_picture(
        &mut self,
        id: AssetId,
        (file, reason): (String, String),
        seen: StoreVersion,
    ) {
        self.finished.push_back(Done {
            named: Named::Image(id),
            file,
            content: Err(reason),
            seen: Some(seen),
        });
    }

    /// The next finished asset, in the order in which the threads finished.
    pub(crate) fn next(&mut self) -> Option<Done> {
        self.collect();
        self.finished.pop_front()
    }

    /// Keeps a model or a sheet until its pictures are loaded or failed.
    pub(crate) fn keep(&mut self, id: AssetId, asset: WithPictures, images: Vec<AssetId>) {
        self.with_pictures.push((id, asset, images));
    }

    /// Takes out the models and the sheets whose pictures are all done.
    pub(crate) fn take_ready(
        &mut self,
        is_done: impl Fn(AssetId) -> bool,
    ) -> Vec<(AssetId, WithPictures)> {
        let (ready, waiting) = std::mem::take(&mut self.with_pictures)
            .into_iter()
            .partition(|(_, _, images)| images.iter().all(|image| is_done(*image)));
        self.with_pictures = waiting;
        let ready: Vec<_> = ready;
        ready
            .into_iter()
            .map(|(id, asset, _)| (id, asset))
            .collect()
    }

    fn collect(&mut self) {
        let Some(threads) = &self.threads else {
            return;
        };
        let Ok(done) = threads.done.lock() else {
            return;
        };
        while let Ok(done) = done.try_recv() {
            self.reading = self.reading.saturating_sub(1);
            self.finished.push_back(done);
        }
    }
}

/// Reads a file. A loader that panics costs one asset, and not the thread.
fn work(job: Job) -> Done {
    let content = catch_unwind(AssertUnwindSafe(|| read(&job.reader, job.named, &job.file)));
    Done {
        named: job.named,
        content: content.unwrap_or_else(|_| Err("the loader stopped with a panic".to_string())),
        file: job.file,
        seen: None,
    }
}

/// Starts the threads: one for each processor core but one, and four at most. They end when
/// the queue is dropped.
fn start_threads() -> Threads {
    let (jobs, waiting) = mpsc::channel::<Job>();
    let (finished, done) = mpsc::channel();
    let waiting = Arc::new(Mutex::new(waiting));
    let cores = std::thread::available_parallelism().map_or(2, usize::from);
    for index in 0..cores.saturating_sub(1).clamp(1, 4) {
        let (waiting, finished) = (Arc::clone(&waiting), finished.clone());
        let run = move || loop {
            let job = match waiting.lock() {
                Ok(waiting) => waiting.recv(),
                Err(_) => return,
            };
            let Ok(job) = job else {
                return;
            };
            if finished.send(work(job)).is_err() {
                return;
            }
        };
        let thread = std::thread::Builder::new().name(format!("vibe-assets-{index}"));
        if let Err(err) = thread.spawn(run) {
            log::warn!("A thread for loading assets could not be started: {err}");
        }
    }
    Threads {
        jobs,
        done: Mutex::new(done),
    }
}
