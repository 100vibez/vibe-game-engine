//! A running game loads, removes and changes scenes (REQ-SCENE-025).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vibe_assets::AssetRoot;
use vibe_core::ecs::World;

use crate::game::{read_scene, spawn_document, InitialSceneError, SceneSource};
use crate::packed_scenes::{spawn_runtime_scene, PackedScenes};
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
    /// The entities of the scene are in the world. The handle names the spawn
    /// ([`SceneSpawner::entities`]).
    Loaded(SceneHandle),
    /// The scene could not be read or spawned. The world is as it was before the request.
    Failed(Arc<SceneError>),
    /// The scene was loaded, and was removed since.
    Removed,
}

impl SceneState {
    /// Whether the scene is in the world.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        matches!(self, Self::Loaded(_))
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
            Self::Runtime(scene) => spawn_runtime_scene(world, &scene),
        }
    }
}

/// What a system asked for.
enum Ask {
    Load(SceneSource),
    Remove,
    Change(SceneSource),
}

/// The scenes of a running game: a system asks here for a scene to be loaded, for a loaded
/// scene to be removed, and for a change to another scene.
///
/// The engine does what was asked once in a frame, in the phase `Input`, before the systems
/// of the game run. So the entities of a scene that was asked for in one frame exist in the
/// next frame, and those of a removed scene are gone. The requests of a frame are done in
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
/// A game that was given a pack of scenes (`Game::scene_pack`) reads every
/// [`SceneSource::File`] from the pack, by the same path, or by its path against the asset
/// root when it is a path in that folder (ADR-0034). Nothing else changes: the
/// requests, their order and their point in the frame are the same.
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
    /// The pack that scenes with a path are read from. `None` reads their text files.
    pack: Option<Arc<PackedScenes>>,
}
vibe_core::resource!(Scenes);

impl Scenes {
    /// Asks for a scene to be loaded, next to the scenes that are loaded.
    pub fn load(&mut self, scene: SceneSource) -> SceneRequest {
        self.ask(Ask::Load(scene))
    }

    /// Asks for every loaded scene to be removed and for this one to be loaded, in one step.
    pub fn change_to(&mut self, scene: SceneSource) -> SceneRequest {
        self.ask(Ask::Change(scene))
    }

    /// Asks for a loaded scene to be removed. A request that is not loaded when the engine
    /// comes to it is left as it is, with a warning in the log.
    pub fn remove(&mut self, scene: SceneRequest) {
        self.asked.push((scene, Ask::Remove));
    }

    /// What became of a request. A request that this resource did not give is
    /// [`SceneState::Removed`].
    #[must_use]
    pub fn state(&self, request: SceneRequest) -> SceneState {
        let state = self.states.get(&request).cloned();
        state.unwrap_or(SceneState::Removed)
    }

    /// The request of the scene that was given to `Game`. `None` for a game without one.
    #[must_use]
    pub fn initial(&self) -> Option<SceneRequest> {
        self.initial
    }

    /// The requests whose scenes are in the world, in the order in which they were made.
    #[must_use]
    pub fn loaded(&self) -> Vec<SceneRequest> {
        let loaded = self.states.iter().filter(|(_, state)| state.is_loaded());
        let mut loaded: Vec<SceneRequest> = loaded.map(|(request, _)| *request).collect();
        loaded.sort_unstable();
        loaded
    }

    /// Makes every scene with a path come from the pack.
    pub(crate) fn read_from_pack(&mut self, pack: Arc<PackedScenes>) {
        self.pack = Some(pack);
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
        let Some(SceneState::Loaded(handle)) = self.states.get(&request) else {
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
        for loaded in self.loaded() {
            self.remove_now(world, loaded);
        }
    }

    /// Reads a scene and checks it. A scene with a path comes from the pack of the game,
    /// when it has one: the text file is then not read, also when the pack does not have
    /// the scene.
    fn read(&self, world: &World, from: SceneSource) -> Result<ReadScene, SceneError> {
        if let (Some(pack), SceneSource::File(path)) = (&self.pack, &from) {
            let scene = pack.scene(&name_in_pack(world, path))?;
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
            if alone {
                self.remove_all(world);
            }
            scene.spawn(world)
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
        self.states.insert(request, state);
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
        match ask {
            Ask::Load(from) => scenes.load_now(world, request, from, false),
            Ask::Change(from) => scenes.load_now(world, request, from, true),
            Ask::Remove => scenes.remove_now(world, request),
        }
    }
    world.insert_resource(scenes);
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
