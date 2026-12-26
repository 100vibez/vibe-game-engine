//! The threads that make the copies of the renderer: the textures of a picture and the
//! meshes of a model (REQ-ASSET-009).
//!
//! Making a copy takes long: a picture is decoded, made smaller for its mipmaps and
//! compressed, and the vertices of a model are put together. A frame does none of this. It
//! gives the work to these threads, and takes what they have finished.

use std::collections::{HashMap, HashSet, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use vibe_assets::gpu_texture::{GpuTexture, TextureContent};
use vibe_assets::{AssetId, PictureSettings};

use super::model::{Model, ModelCopies};
use super::textures::{MaterialTextures, TextureId};
use crate::asset_loading::{Named, Outdated, Stores};
use crate::asset_queue::AssetBudget;

/// Finished copies that may wait for a frame to take them. A thread that has one more waits
/// itself, which limits the memory that prepared textures need.
const WAITING_COPIES: usize = 4;

/// What a thread has made.
pub(super) enum Made {
    /// The textures of a picture, one for each content that was asked for.
    Textures {
        id: TextureId,
        /// What messages call the picture.
        name: String,
        contents: Vec<TextureContent>,
        /// How the picture asks to be read. It holds from when the textures are taken, so
        /// that textures of before are read as before until then.
        settings: PictureSettings,
        textures: Result<Vec<GpuTexture>, String>,
    },
    /// The meshes of a model.
    Model {
        id: AssetId,
        /// The path of the model, for messages.
        file: String,
        copies: Result<ModelCopies, String>,
    },
}

impl Made {
    /// What messages call the asset.
    pub fn name(&self) -> &str {
        match self {
            Self::Textures { name, .. } => name,
            Self::Model { file, .. } => file,
        }
    }
}

/// How a frame takes the copies that the threads have finished.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TakeCopies {
    /// Until this time is used, and at least one, so that loading always moves on.
    Within(Duration),
    /// All that were asked for. The frame waits for them.
    All,
}

/// What the table of objects waits for. It is made again when one of them is there, and not
/// in every frame.
#[derive(Default)]
pub(super) struct Waits {
    /// Assets that were not loaded when the table was made.
    assets: Vec<Named>,
    /// Whether the table needs a copy that a thread is making.
    copies: bool,
    /// Whether a copy was taken since the table was made.
    arrived: bool,
}

impl Waits {
    /// The table needs an asset that is not loaded yet.
    pub fn for_asset(&mut self, named: Named) {
        if !self.assets.contains(&named) {
            self.assets.push(named);
        }
    }

    /// The table needs a copy that a thread is making.
    pub fn for_copy(&mut self) {
        self.copies = true;
    }

    /// A frame took a copy.
    pub fn copy_arrived(&mut self) {
        self.arrived |= self.copies;
    }

    /// A copy that the table draws with is out of date: it was dropped, or it stays until
    /// the copy of the new data is there. The table is made again, which asks for that copy.
    pub fn copy_dropped(&mut self) {
        self.arrived = true;
    }

    /// Whether the table waits for anything.
    pub fn is_waiting(&self) -> bool {
        self.copies || !self.assets.is_empty()
    }

    /// The assets that the table waits for and that are not there yet.
    pub fn missing<'a>(&'a self, stores: Stores<'a>) -> impl Iterator<Item = Named> + 'a {
        let assets = self.assets.iter().copied();
        assets.filter(move |named| stores.is_waiting(*named))
    }

    /// Whether something that the table waits for is there now.
    pub fn is_over(&self, stores: Stores<'_>) -> bool {
        let is_here = |named: &Named| !stores.is_waiting(*named);
        self.arrived || self.assets.iter().any(is_here)
    }
}

/// The textures of a material, bound for the passes that draw it.
#[derive(Clone)]
pub(super) struct BoundTextures {
    pub group: Arc<wgpu::BindGroup>,
    /// Whether the normal map among them holds directions with a sign, as floats of 16 bits
    /// do (REQ-ASSET-031, criterion 8). The row of an object that is drawn with the group
    /// says so to its shader, so the two are kept together.
    pub normal_has_sign: bool,
}

/// Everything about the copies that are not there yet.
pub(super) struct Copies {
    pub makers: Makers,
    pub waits: Waits,
    pub take: TakeCopies,
    /// The models whose meshes a thread is making.
    pub models: HashSet<AssetId>,
    /// The bind groups of materials that wait for a texture. They show the default texture
    /// in its place, and are forgotten when the table is made again.
    pub bind_groups: HashMap<MaterialTextures, BoundTextures>,
    /// What the stores answered when the renderer last looked for copies that are out of
    /// date (`Stores::outdated`).
    pub seen: Outdated,
    /// The models and the textures that a thread is making, and whose asset had no data in
    /// a frame since the thread began. They are not taken (REQ-ASSET-030).
    pub old_models: HashSet<AssetId>,
    pub old_textures: HashSet<(TextureId, TextureContent)>,
    /// The models whose newest copy, kept or in the making, is made from other data than
    /// the asset has now. The copy is drawn until a newer one is there, and that one is
    /// asked for when no other is on its way (REQ-ASSET-030).
    pub stale_models: HashSet<AssetId>,
    /// The copies of models that arrived while the copy of before was drawn with the
    /// materials of its file. Each takes its place when its textures are there too.
    pub next_models: HashMap<AssetId, Model>,
    /// How many copies of models were taken. Each gets the next number.
    pub model_copies: u32,
    /// The reloads of assets that the renderer has seen (`Stores::reloads`).
    pub reloads: u64,
    /// Picture files that could not be decoded, each with its name and the reason, until
    /// the loading code takes them (REQ-ASSET-008).
    pub undecoded: Vec<(AssetId, String, String)>,
}

impl Copies {
    /// A new table of objects is made: it waits for nothing yet.
    pub fn begin_table(&mut self) {
        self.waits = Waits::default();
        self.bind_groups.clear();
    }
}

impl Default for Copies {
    /// Nothing is asked for. A frame takes copies within the default of [`AssetBudget`].
    fn default() -> Self {
        Self {
            makers: Makers::new(),
            waits: Waits::default(),
            take: TakeCopies::Within(AssetBudget::default().0),
            models: HashSet::new(),
            bind_groups: HashMap::new(),
            seen: Outdated::default(),
            old_models: HashSet::new(),
            old_textures: HashSet::new(),
            stale_models: HashSet::new(),
            next_models: HashMap::new(),
            model_copies: 0,
            reloads: 0,
            undecoded: Vec::new(),
        }
    }
}

/// Work for a thread. `lost` is what the thread gives back when the work panics.
struct Job {
    work: Box<dyn FnOnce() -> Made + Send>,
    lost: Made,
}

/// The threads that make copies, and what they have finished.
pub(super) struct Makers {
    jobs: Option<Sender<Job>>,
    made: Mutex<Receiver<Made>>,
    finished: SyncSender<Made>,
    /// Copies that were made on the thread of the frame, because no other thread runs.
    made_here: VecDeque<Made>,
    /// The names of the copies that were asked for and not taken yet.
    pending: Vec<String>,
}

impl Makers {
    /// Nothing is started until the first copy is asked for.
    pub fn new() -> Self {
        let (finished, made) = mpsc::sync_channel(WAITING_COPIES);
        Self {
            jobs: None,
            made: Mutex::new(made),
            finished,
            made_here: VecDeque::new(),
            pending: Vec::new(),
        }
    }

    /// The number of copies that were asked for and not taken yet.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// What they are copies of, by name.
    pub fn pending_names(&self) -> &[String] {
        &self.pending
    }

    /// Gives work to the threads. `lost` is taken in its place if the work panics, so that
    /// a decoder that panics costs one copy, and not the program.
    pub fn make(&mut self, work: impl FnOnce() -> Made + Send + 'static, lost: Made) {
        let finished = &self.finished;
        let jobs = self.jobs.get_or_insert_with(|| start_threads(finished));
        let job = Job {
            work: Box::new(work),
            lost,
        };
        self.pending.push(job.lost.name().to_owned());
        if let Err(mpsc::SendError(job)) = jobs.send(job) {
            self.made_here.push_back(run(job));
        }
    }

    /// The next finished copy. With `wait`, a copy that is still being made is waited for.
    pub fn take(&mut self, wait: bool) -> Option<Made> {
        if self.pending.is_empty() {
            return None;
        }
        let made = self.made_here.pop_front().or_else(|| {
            let made = self.made.lock().ok()?;
            if wait {
                made.recv().ok()
            } else {
                made.try_recv().ok()
            }
        })?;
        let name = made.name();
        let taken = self.pending.iter().position(|pending| pending == name);
        self.pending.swap_remove(taken.unwrap_or(0));
        Some(made)
    }
}

fn run(job: Job) -> Made {
    catch_unwind(AssertUnwindSafe(job.work)).unwrap_or(job.lost)
}

/// Starts the threads: one for each processor core but one, and eight at most. They end
/// when the renderer is dropped.
fn start_threads(finished: &SyncSender<Made>) -> Sender<Job> {
    let (jobs, waiting) = mpsc::channel::<Job>();
    let waiting = Arc::new(Mutex::new(waiting));
    let cores = std::thread::available_parallelism().map_or(2, usize::from);
    for index in 0..cores.saturating_sub(1).clamp(1, 8) {
        let (waiting, finished) = (Arc::clone(&waiting), finished.clone());
        let work = move || loop {
            let job = match waiting.lock() {
                Ok(waiting) => waiting.recv(),
                Err(_) => return,
            };
            let Ok(job) = job else {
                return;
            };
            if finished.send(run(job)).is_err() {
                return;
            }
        };
        let thread = std::thread::Builder::new().name(format!("vibe-copies-{index}"));
        if let Err(err) = thread.spawn(work) {
            log::warn!("A thread for the copies of the renderer could not be started: {err}");
        }
    }
    jobs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(name: &str) -> Made {
        Made::Model {
            id: AssetId::generate(),
            file: name.to_owned(),
            copies: Err("not made".to_string()),
        }
    }

    fn name_of(made: Option<Made>) -> Option<String> {
        made.map(|made| made.name().to_owned())
    }

    /// REQ-ASSET-009: the work is done on other threads, and a frame takes what is finished.
    #[test]
    fn req_asset_009_copies_are_made_on_other_threads() {
        let here = std::thread::current().id();
        let mut makers = Makers::new();
        assert!(makers.take(true).is_none());
        let work = move || {
            assert_ne!(std::thread::current().id(), here);
            failed("made")
        };
        makers.make(work, failed("lost"));
        assert_eq!(makers.pending_names(), ["lost"]);
        assert_eq!(name_of(makers.take(true)).as_deref(), Some("made"));
        assert_eq!(makers.pending(), 0);
    }

    /// Work that panics costs one copy: the frame takes what was given for that case.
    #[test]
    fn work_that_panics_gives_what_was_named_for_that() {
        let mut makers = Makers::new();
        makers.make(|| panic!("a decoder that panics"), failed("lost"));
        makers.make(|| failed("made"), failed("lost too"));
        let mut names = [name_of(makers.take(true)), name_of(makers.take(true))];
        names.sort();
        assert_eq!(names.map(Option::unwrap_or_default), ["lost", "made"]);
        assert!(makers.take(false).is_none());
    }

    /// The table is made again when something that it waits for is there, and not before.
    #[test]
    fn req_asset_009_the_table_waits_until_a_copy_or_an_asset_is_there() {
        let models = vibe_assets::Assets::default();
        let (images, skies, fonts) = Default::default();
        let stores = Stores::new(&models, &images, &skies, &fonts);
        let mut waits = Waits::default();
        // A copy that nobody waits for changes nothing.
        waits.copy_arrived();
        assert!(!waits.is_waiting() && !waits.is_over(stores));

        waits.for_copy();
        assert!(waits.is_waiting() && !waits.is_over(stores));
        waits.copy_arrived();
        assert!(waits.is_over(stores));

        // An asset that is not loaded is waited for until its state says more.
        let mut waits = Waits::default();
        let model = AssetId::generate();
        waits.for_asset(Named::Model(model));
        waits.for_asset(Named::Model(model));
        assert!(waits.is_waiting() && !waits.is_over(stores));
        let mut models = vibe_assets::Assets::<vibe_assets::Model>::default();
        let failed = vibe_assets::LoadState::Failed("no such file".to_string());
        models.set_load_state(&vibe_assets::Handle::new(model), failed);
        assert!(waits.is_over(Stores::new(&models, &images, &skies, &fonts)));
    }
}
