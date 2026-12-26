//! A running game loads, removes and changes scenes (REQ-SCENE-025), and loads a scene or
//! changes to one in the background (REQ-SCENE-044, REQ-SCENE-045).

mod held;
mod named;
mod removal;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vibe_assets::{AssetPath, AssetReader, AssetRoot};
use vibe_core::ecs::World;

use crate::frame_trace::TraceEvent;
use crate::game::{read_scene, spawn_document, InitialSceneError, SceneSource};
use crate::open_worlds::{drop_from_background, in_background, load_in_background};
use crate::open_worlds::{load_text_in_background, SceneHandovers, TextRead};
use crate::packed_scenes::{spawn_runtime_scene, PackedScenes};
use crate::scene::{ComponentRegistry, SceneSources};
use crate::scene::{RuntimeScene, SceneDocument, SceneError, SceneHandle, SceneSpawner};

/// One request to load a scene. [`Scenes::load`] and [`Scenes::change_to`] return it, and
/// [`Scenes::state`] says what became of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SceneRequest(u64);

/// What became of a request to load a scene.
#[derive(Clone, Debug)]
pub enum SceneState {
    /// The engine has not done the request yet. It does so before the systems of the next
    /// frame run.
    Waiting,
    /// The scene is loaded in the background ([`Scenes::load_in_background`],
    /// [`Scenes::change_to_in_background`]): it is being read, or its entities are put
    /// into the world over some frames. Some of them can be in the world.
    Loading,
    /// The entities of the scene are in the world. The handle names the spawn
    /// ([`SceneSpawner::entities`]).
    Loaded(SceneHandle),
    /// The scene could not be read or spawned. The world is as it was before the request.
    Failed(Arc<SceneError>),
    /// Only the surviving units of a packed scene remain.
    Removing(SceneHandle),
    /// The scene was loaded, and was removed since.
    Removed,
}

impl SceneState {
    /// Whether the scene is in the world.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        matches!(self, Self::Loaded(_))
    }

    /// Whether the scene is on its way into the world, in the background.
    #[must_use]
    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading)
    }

    /// Whether the scene could not be loaded.
    #[must_use]
    pub fn is_failed(&self) -> bool {
        matches!(self, Self::Failed(_))
    }
}

/// A scene that was read and found valid, and is not in the world yet.
enum ReadScene {
    Text(Box<SceneDocument>),
    Runtime(RuntimeScene),
}

impl ReadScene {
    fn spawn(self, world: &mut World) -> Result<SceneHandle, SceneError> {
        match self {
            Self::Text(scene) => spawn_document(world, *scene),
            Self::Runtime(scene) => spawn_runtime_scene(world, scene),
        }
    }
}

/// What a system asked for.
enum Ask {
    Load(SceneSource),
    LoadInBackground(SceneSource),
    Remove,
    Gradual,
    Change(SceneSource),
    ChangeInBackground(SceneSource),
}

/// The scenes of a running game: a system asks here for a scene to be loaded, for a loaded
/// scene to be removed, and for a change to another scene.
///
/// The engine does what was asked once in a frame, in the phase `Input`, before the systems
/// of the game run. So the entities of a scene that was asked for in one frame exist in the
/// next frame, and those of a removed scene are gone unless [`Scenes::remove_gradually`]
/// was used. The requests of a frame are done in
/// the order in which they were made.
///
/// A change removes every scene that was loaded through this resource and loads the new
/// one, in the same step: no frame sees both, and no frame sees neither. An entity that the
/// game made in code stays through all of this.
///
/// A scene that cannot be read or spawned is written to the log once. Its request has the
/// state [`SceneState::Failed`], and the world is as it was: a change that fails removes
/// nothing.
///
/// The scene that was given to `Game` is the first request ([`Scenes::initial`]).
///
/// **In the background.** [`Scenes::load`] reads and spawns a scene in one frame, which a
/// large scene makes long. [`Scenes::load_in_background`] does not stop a frame, for a
/// scene with a path in a game that was given a pack of scenes: the scene is read and
/// decoded on another thread, and then put into the world unit by unit, within the budget
/// of time that the parts of worlds have ([`WorldLoadSettings::budget`]). A unit is an
/// entity without a parent with everything under it, together with each unit that a
/// component of it names an entity of. A unit appears whole, before the systems of a
/// frame run. The request is [`SceneState::Loading`] from the frame in which the engine
/// comes to it until the frame in which the last unit appears, and then
/// [`SceneState::Loaded`], with the world that [`Scenes::load`] gives. A game waits for
/// that before it uses the scene.
///
/// [`WorldLoadSettings::budget`]: crate::WorldLoadSettings::budget
///
/// [`Scenes::change_to_in_background`] is a change that loads in that way. The scenes
/// that are loaded stay whole while the new scene is read and its units appear. In the
/// frame in which it takes over, every scene that was asked for before the change is
/// removed. The request is [`SceneState::Loaded`] with its first picture. So no frame has the new scene
/// whole next to an old one, and none has neither. A scene that is asked for after the
/// change stays. A change that fails removes nothing.
///
/// A game that was given a pack of scenes (`Game::scene_pack`) reads every
/// [`SceneSource::File`] from the pack, by the same path, or by its path against the asset
/// root when it is a path in that folder (ADR-0034). A name with an identity is found
/// first. Nothing else changes: the requests, their order and their point in the frame are the same.
///
/// ```
/// use vibe_engine::ecs::ResMut;
/// use vibe_engine::prelude::*;
///
/// fn to_the_next_level(mut scenes: ResMut<Scenes>) {
///     let level = scenes.change_to(SceneSource::File("levels/two.vscene".into()));
///     // In a later frame:
///     if scenes.state(level).is_failed() {
///         // Show a message.
///     }
/// }
/// ```
#[derive(Default)]
pub struct Scenes {
    next: u64,
    asked: Vec<(SceneRequest, Ask)>,
    states: HashMap<SceneRequest, SceneState>,
    initial: Option<SceneRequest>,
    entries: HashMap<SceneRequest, AssetPath>,
    /// The pack that scenes with a path are read from. `None` reads their text files.
    pack: Option<Arc<PackedScenes>>,
    /// The change whose scene is in the world and whose picture is not shown yet.
    held: Option<SceneRequest>,
}
vibe_core::resource!(Scenes);

impl Scenes {
    /// Asks for a scene to be loaded, next to the scenes that are loaded.
    pub fn load(&mut self, scene: SceneSource) -> SceneRequest {
        self.ask(Ask::Load(scene))
    }

    /// Asks for a scene to be loaded next to the scenes that are loaded, without a long
    /// frame: read on another thread, and put into the world over some frames. The
    /// request is [`SceneState::Loading`] meanwhile.
    ///
    /// A [`SceneSource::File`] comes from the pack of scenes of the game, when it has one.
    /// Every other scene, a text file, an embedded scene or a document, is read and built on
    /// the same thread with the registry, the sources and the [`AssetReader`] that the world
    /// has in the frame of the request (ADR-0166). Only a world without the thread, which a
    /// [`crate::Game`] always has, loads it as [`Scenes::load`] does, in one frame.
    pub fn load_in_background(&mut self, scene: SceneSource) -> SceneRequest {
        self.ask(Ask::LoadInBackground(scene))
    }

    /// Asks for every loaded scene to be removed and for this one to be loaded, in one step.
    /// A scene that is loading in the background is dropped as [`Scenes::remove`] drops
    /// it.
    pub fn change_to(&mut self, scene: SceneSource) -> SceneRequest {
        self.ask(Ask::Change(scene))
    }

    /// Asks for a change to this scene without a long frame (ADR-0166). The scene is read
    /// as [`Scenes::load_in_background`] reads it, and the request is
    /// [`SceneState::Loading`] meanwhile. Its entities are staged: put into the world over
    /// some frames, turned off and marked [`crate::Staged`], with ids of their own that
    /// may be those of the scenes that the change replaces, as a restart has.
    ///
    /// Once every unit is in and no entity of the scene waits for an asset, the scene is
    /// handed over in one step: if an id of it is live in a scene that stays, the request
    /// fails and nothing is removed; otherwise every scene asked for before this request is
    /// removed, loaded or still on its way, and the new scene is turned on. An asset that
    /// failed does not hold the change. In a game that draws, the picture of the old scene
    /// stays and no time passes until the new one has its copies on the GPU and its light, for
    /// 12 s at most; the request is [`SceneState::Loaded`] in its first picture. The systems
    /// of `Update` run meanwhile, with a time of zero, so that a level can set itself up: what
    /// they spawn is seen and heard unless they give it the mark [`crate::Staged`] of the
    /// request, or wait for `Loaded`. See [`Scenes::has_taken_over`].
    pub fn change_to_in_background(&mut self, scene: SceneSource) -> SceneRequest {
        self.ask(Ask::ChangeInBackground(scene))
    }

    /// Asks for a loaded scene to be removed. A scene that is loading in the background
    /// is dropped: what is in the world of it is removed, and the rest never appears. Any
    /// other request that is not loaded when the engine comes to it is left as it is, with
    /// a warning in the log.
    pub fn remove(&mut self, scene: SceneRequest) {
        self.asked.push((scene, Ask::Remove));
    }

    /// What became of a request. A request that this resource did not give is
    /// [`SceneState::Removed`].
    #[must_use]
    pub fn state(&self, request: SceneRequest) -> SceneState {
        if self.is_held(request) {
            return SceneState::Loading;
        }
        self.in_world(request)
    }

    /// The request of the scene that was given to `Game`. `None` for a game without one.
    #[must_use]
    pub fn initial(&self) -> Option<SceneRequest> {
        self.initial
    }

    /// The requests that are [`SceneState::Loaded`], in the order in which they were made.
    #[must_use]
    pub fn loaded(&self) -> Vec<SceneRequest> {
        let mut loaded = self.all_in_world();
        loaded.retain(|request| !self.is_held(*request));
        loaded
    }

    /// Makes every scene with a path come from the pack.
    pub(crate) fn read_from_pack(&mut self, pack: Arc<PackedScenes>) {
        self.pack = Some(pack);
    }

    /// Notes what became of a scene that was loaded in the background.
    pub(crate) fn note(&mut self, request: SceneRequest, state: SceneState) {
        if matches!(state, SceneState::Failed(_) | SceneState::Removed) {
            self.entries.remove(&request);
        }
        self.states.insert(request, state);
    }

    /// Notes the scene of `Game` as the first request.
    pub(crate) fn load_initial(&mut self, scene: SceneSource) {
        self.initial = Some(self.load(scene));
    }

    fn ask(&mut self, ask: Ask) -> SceneRequest {
        self.next += 1;
        let request = SceneRequest(self.next);
        self.states.insert(request, SceneState::Waiting);
        self.asked.push((request, ask));
        request
    }

    fn remove_now(&mut self, world: &mut World, request: SceneRequest) {
        self.entries.remove(&request);
        if drop_from_background(world, request) {
            self.states.insert(request, SceneState::Removed);
            return;
        }
        let Some(SceneState::Loaded(handle) | SceneState::Removing(handle)) =
            self.states.get(&request)
        else {
            log::warn!("A scene that is not loaded was asked to be removed");
            return;
        };
        // The handle is of this world and was not removed, so this does not fail.
        if let Err(error) = SceneSpawner::despawn(world, *handle) {
            log::warn!("{error}");
        }
        self.states.insert(request, SceneState::Removed);
    }

    fn remove_all(&mut self, world: &mut World) {
        for loaded in self.all_in_world().into_iter().chain(in_background(world)) {
            self.remove_now(world, loaded);
        }
    }

    /// Removes every loaded scene that was asked for before `request`: a change to the
    /// scene of `request`, which was loaded in the background, is done.
    pub(crate) fn remove_loaded_before(&mut self, world: &mut World, request: SceneRequest) {
        for loaded in self.replacing() {
            if loaded < request {
                self.remove_now(world, loaded);
            }
        }
    }

    /// Starts to load a scene in the background: a scene with a path from the pack of the
    /// game, or else the text of the scene, is given to the thread. Only a world without
    /// the thread loads it here. With `alone`, it is a change of scene.
    fn load_in_background_now(
        &mut self,
        world: &mut World,
        request: SceneRequest,
        from: SceneSource,
        alone: bool,
    ) {
        crate::frame_trace::note(world, TraceEvent::Requested(request));
        if let (Some(_), SceneSource::File(path)) = (&self.pack, &from) {
            if load_in_background(world, request, name_in_pack(world, path), alone) {
                self.states.insert(request, SceneState::Loading);
                return;
            }
        }
        let text = text_read(world, from.clone());
        if load_text_in_background(world, request, name_of(&from), text, alone) {
            self.states.insert(request, SceneState::Loading);
            return;
        }
        self.load_now(world, request, from, alone);
    }

    /// Reads a scene and checks it. A scene with a path comes from the pack of the game,
    /// when it has one: the text file is then not read, also when the pack does not have
    /// the scene.
    fn read(&self, world: &World, from: SceneSource) -> Result<ReadScene, SceneError> {
        if let (Some(pack), SceneSource::File(path)) = (&self.pack, &from) {
            let scene = pack.scene(&name_in_pack(world, path))?;
            // Validate the entire scene before handover. Unit spawning alone
            // would allow an absent parent to resolve against the running world.
            SceneSpawner::check_runtime(&scene)?;
            return Ok(ReadScene::Runtime(scene));
        }
        let scene = read_scene(from)?;
        SceneSpawner::check(world, &scene)?;
        Ok(ReadScene::Text(Box::new(scene)))
    }

    /// Loads a scene. With `alone`, every loaded scene is removed first, once the new one is
    /// read and found valid.
    fn load_now(
        &mut self,
        world: &mut World,
        request: SceneRequest,
        from: SceneSource,
        alone: bool,
    ) {
        let loaded = self.read(world, from).and_then(|scene| {
            if !alone {
                return scene.spawn(world);
            }
            let replaced = self.replace(world, scene)?;
            SceneHandovers::count(world);
            Ok(replaced)
        });
        let state = match loaded {
            Ok(handle) => SceneState::Loaded(handle),
            Err(error) => {
                let which = if self.initial == Some(request) {
                    "initial "
                } else {
                    ""
                };
                log::error!("The {which}scene is not loaded: {error}");
                SceneState::Failed(Arc::new(error))
            }
        };
        self.note(request, state);
    }
}

/// The name in the pack of a scene that the game names by `path`: its path against the
/// asset root when it is in that folder, as the project names its scenes
/// (`Project::scene_file`) and a build names them in its pack (ADR-0034), or else the path
/// as it is.
fn name_in_pack(world: &World, path: &Path) -> PathBuf {
    let root = world.get_resource::<AssetRoot>();
    let root = root
        .map(AssetRoot::folder)
        .filter(|root| root.is_absolute());
    let under = root.and_then(|root| path.strip_prefix(root).ok());
    under.unwrap_or(path).to_path_buf()
}

/// Does the requests that systems made since the last time, in their order.
///
/// It runs before the startup systems, for the scene of `Game`, and then in the phase
/// `Input` of every frame.
pub(crate) fn do_scene_requests(world: &mut World) {
    let has_work = |scenes: &Scenes| !scenes.asked.is_empty();
    if !world.get_resource::<Scenes>().is_some_and(has_work) {
        return;
    }
    let Some(mut scenes) = world.remove_resource::<Scenes>() else {
        return;
    };
    for (request, ask) in std::mem::take(&mut scenes.asked) {
        let Some(ask) = scenes.accepted(world, request, ask) else {
            continue;
        };
        match ask {
            Ask::Load(from) => scenes.load_now(world, request, from, false),
            Ask::LoadInBackground(from) => {
                scenes.load_in_background_now(world, request, from, false);
            }
            Ask::Change(from) => scenes.load_now(world, request, from, true),
            Ask::ChangeInBackground(from) => {
                scenes.load_in_background_now(world, request, from, true);
            }
            Ask::Remove => scenes.remove_now(world, request),
            Ask::Gradual => {
                if let SceneState::Loaded(handle) = scenes.state(request) {
                    scenes.note(request, SceneState::Removing(handle));
                    crate::open_worlds::queue_scene(world, request, handle);
                }
            }
        }
    }
    world.insert_resource(scenes);
}

/// Spawns `scene` in place of the scene that was given to `Game` (REQ-CORE-025): the spawn
/// of [`Scenes::initial`] is removed when it is loaded, and `scene` is spawned as the new
/// state of that request. The scene is checked first, so that one that cannot be spawned
/// leaves the world as it was. Every other scene, every entity that the game made in code,
/// also under an entity of the scene, and every resource stay; the settings of the scene
/// are put into their resources as a spawn puts them. Gives the handle of the new spawn.
pub(crate) fn restart_initial_scene(
    world: &mut World,
    scene: SceneDocument,
) -> Result<SceneHandle, Arc<SceneError>> {
    SceneSpawner::check(world, &scene).map_err(Arc::new)?;
    let mut scenes = world.remove_resource::<Scenes>().unwrap_or_default();
    let initial = scenes.initial.unwrap_or_else(|| {
        scenes.next += 1;
        SceneRequest(scenes.next)
    });
    scenes.entries.remove(&initial);
    if let Some(SceneState::Loaded(handle) | SceneState::Removing(handle)) =
        scenes.states.get(&initial)
    {
        // The handle is of this world and was not removed, so this does not fail.
        if let Err(error) = SceneSpawner::despawn(world, *handle) {
            log::warn!("{error}");
        }
    }
    let spawned = spawn_document(world, scene).map_err(Arc::new);
    let state = match &spawned {
        Ok(handle) => SceneState::Loaded(*handle),
        Err(error) => SceneState::Failed(Arc::clone(error)),
    };
    scenes.initial = Some(initial);
    scenes.states.insert(initial, state);
    world.insert_resource(scenes);
    if spawned.is_ok() {
        world.remove_resource::<InitialSceneError>();
    }
    spawned
}

/// Loads the scene of `Game`, and gives its failure as the resource [`InitialSceneError`].
pub(crate) fn load_initial_scene(world: &mut World) {
    do_scene_requests(world);
    let scenes = world.get_resource::<Scenes>();
    let state = scenes.and_then(|scenes| Some(scenes.state(scenes.initial()?)));
    if let Some(SceneState::Failed(error)) = state {
        world.insert_resource(InitialSceneError { error });
    }
}

/// What the reader thread needs to read a text scene: copies of the registry, the sources of
/// instances and the reader of files that the world has now (ADR-0166, decision 1).
fn text_read(world: &World, from: SceneSource) -> TextRead {
    let registry = world.get_resource::<ComponentRegistry>().cloned();
    let sources = world.get_resource::<SceneSources>().cloned();
    let files = world.get_resource::<AssetReader>().cloned();
    TextRead::new(
        from,
        registry.unwrap_or_else(ComponentRegistry::with_builtins),
        sources.unwrap_or_default(),
        files.unwrap_or_default(),
    )
}

/// The name of a scene for the log.
fn name_of(from: &SceneSource) -> String {
    match from {
        SceneSource::File(path) => path.display().to_string(),
        SceneSource::Embedded(_) => "embedded scene".to_owned(),
        SceneSource::Document(document) => document.name.clone(),
    }
}
