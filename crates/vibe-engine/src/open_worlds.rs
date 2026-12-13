//! A running game opens a world, and the engine keeps the cells near the load points of the
//! game in the running world (REQ-SCENE-037).

mod cells;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vibe_core::ecs::World;
use vibe_core::App;

use crate::game::{read_scene, spawn_document, SceneSource};
use crate::packed_scenes::{spawn_runtime_scene, PackedScenes};
use crate::scene::{Cell, SceneError, SceneHandle, SceneSpawner};
use crate::scenes::do_scene_requests;
use cells::{load_points, OpenCell};
pub use cells::{CellState, LoadPoint, WorldLoadSettings};

/// One request to open a world. [`Worlds::open`] returns it, and [`Worlds::state`] says
/// what became of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorldRequest(u64);

/// What became of a request to open a world.
#[derive(Clone, Debug)]
pub enum WorldState {
    /// The engine has not done the request yet. It does so before the systems of the next
    /// frame run.
    Waiting,
    /// The world is open: its always loaded part is in the running world. The handle names
    /// the spawn of that part ([`SceneSpawner::entities`]).
    Open(SceneHandle),
    /// The world could not be read or its always loaded part could not be spawned. The
    /// running world is as it was before the request.
    Failed(Arc<SceneError>),
    /// The world was open, and was closed since.
    Closed,
}

impl WorldState {
    /// Whether the world is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        matches!(self, Self::Open(_))
    }

    /// Whether the world could not be opened.
    #[must_use]
    pub fn is_failed(&self) -> bool {
        matches!(self, Self::Failed(_))
    }
}

/// What a system asked for.
enum Ask {
    Open(PathBuf),
    Close,
}

/// A world that is open.
struct OpenWorld {
    /// The name of the world in the pack.
    name: String,
    always_loaded: SceneHandle,
    /// The cells that have content, in the order of the header of the world. A world that
    /// was opened from its text scene has none.
    cells: Vec<OpenCell>,
}

/// The worlds of a running game: a system asks here for a world to be opened and for an
/// open world to be closed, and reads what is loaded of it.
///
/// A world is a scene that the build step divided into cells
/// ([`ScenePackSettings::worlds`](crate::ScenePackSettings::worlds)). The game names it by
/// the path of its text scene. An open world has its always loaded part in the running
/// world, and the cells that are near a [`LoadPoint`] of the game
/// ([`WorldLoadSettings`]). The engine loads and removes cells once in a frame, in the
/// phase `Input`, after the requests for scenes ([`Scenes`](crate::Scenes)) and before the
/// systems of the game run. A cell is read and spawned in that one step.
///
/// The entities of a cell are one spawn, with a handle of its own ([`CellState::Loaded`]).
/// A cell that is removed takes its entities that are alive with it, wherever the game
/// moved them. An entity that the game made in code stays. A cell that is loaded again is
/// as the build made it: what the game changed in it is not kept.
///
/// A cell that cannot be read or spawned is written to the log once. Its state is
/// [`CellState::Failed`] until the world is closed, and the other cells are loaded.
///
/// A game without a pack of scenes (`Game::scene_pack`) opens a world from its text scene.
/// The whole scene is then in the running world, the world has no cells, and load points
/// have no effect.
///
/// A change of scene ([`Scenes::change_to`](crate::Scenes::change_to)) does not close a
/// world. Two worlds can be open at once; the same world cannot, because its entities
/// would have the same ids.
///
/// ```
/// use vibe_engine::ecs::{Commands, ResMut};
/// use vibe_engine::prelude::*;
///
/// fn start(mut worlds: ResMut<Worlds>, mut commands: Commands) {
///     worlds.open("worlds/town.vscene");
///     // The cells around the player are loaded.
///     commands.spawn((Name::new("Player"), Transform::from_xyz(0.0, 1.0, 0.0), LoadPoint));
/// }
/// ```
#[derive(Default)]
pub struct Worlds {
    next: u64,
    asked: Vec<(WorldRequest, Ask)>,
    states: HashMap<WorldRequest, WorldState>,
    open: BTreeMap<WorldRequest, OpenWorld>,
    /// The pack that worlds are read from. `None` reads their text scenes.
    pack: Option<Arc<PackedScenes>>,
}
vibe_core::resource!(Worlds);

impl Worlds {
    /// Asks for a world to be opened, by the path of its text scene.
    pub fn open(&mut self, scene: impl Into<PathBuf>) -> WorldRequest {
        self.next += 1;
        let request = WorldRequest(self.next);
        self.states.insert(request, WorldState::Waiting);
        self.asked.push((request, Ask::Open(scene.into())));
        request
    }

    /// Asks for an open world to be closed: its always loaded part and every loaded cell
    /// are removed. A request that is not open when the engine comes to it is left as it
    /// is, with a warning in the log.
    pub fn close(&mut self, world: WorldRequest) {
        self.asked.push((world, Ask::Close));
    }

    /// What became of a request. A request that this resource did not give is
    /// [`WorldState::Closed`].
    #[must_use]
    pub fn state(&self, world: WorldRequest) -> WorldState {
        let state = self.states.get(&world).cloned();
        state.unwrap_or(WorldState::Closed)
    }

    /// The cells of an open world that have content, each with its state, in the order of
    /// their level, then x, then z. Empty for a world that is not open, and for one that
    /// was opened from its text scene.
    #[must_use]
    pub fn cells(&self, world: WorldRequest) -> Vec<(Cell, CellState)> {
        let cells = self.open.get(&world).map(|open| open.cells.iter());
        let cells = cells.into_iter().flatten();
        cells
            .map(|cell| (cell.of.cell, cell.state.clone()))
            .collect()
    }

    /// The state of one cell of an open world. [`CellState::NotLoaded`] for a cell without
    /// content and for a world that is not open.
    #[must_use]
    pub fn cell(&self, world: WorldRequest, cell: Cell) -> CellState {
        let cells = self.open.get(&world).map(|open| open.cells.iter());
        let found = cells.and_then(|mut cells| cells.find(|known| known.of.cell == cell));
        found.map_or(CellState::NotLoaded, |cell| cell.state.clone())
    }

    fn open_now(&mut self, world: &mut World, request: WorldRequest, scene: &Path) {
        let opened = match &self.pack {
            Some(pack) => open_from_pack(world, pack, scene),
            None => open_from_text(world, scene),
        };
        let state = match opened {
            Ok(open) => {
                let state = WorldState::Open(open.always_loaded);
                self.open.insert(request, open);
                state
            }
            Err(error) => {
                log::error!("The world '{}' is not opened: {error}", scene.display());
                WorldState::Failed(Arc::new(error))
            }
        };
        self.states.insert(request, state);
    }

    fn close_now(&mut self, world: &mut World, request: WorldRequest) {
        let Some(open) = self.open.remove(&request) else {
            log::warn!("A world that is not open was asked to be closed");
            return;
        };
        // The cells first: an entity of a cell can be under one of the always loaded part.
        for cell in open.cells {
            cell.remove(world);
        }
        remove_spawn(world, open.always_loaded);
        self.states.insert(request, WorldState::Closed);
    }
}

/// Removes a spawn of a world. The handle is of this world and was not removed, so this
/// does not fail.
fn remove_spawn(world: &mut World, spawn: SceneHandle) {
    if let Err(error) = SceneSpawner::despawn(world, spawn) {
        log::warn!("{error}");
    }
}

/// Reads the header and the always loaded part of a world from the pack, and spawns that
/// part. No cell is read.
fn open_from_pack(
    world: &mut World,
    pack: &PackedScenes,
    scene: &Path,
) -> Result<OpenWorld, SceneError> {
    let packed = pack.world(scene)?;
    let always_loaded = spawn_runtime_scene(world, &packed.always_loaded)?;
    let cells = packed.header.cells.into_iter().map(OpenCell::new);
    Ok(OpenWorld {
        name: packed.name,
        always_loaded,
        cells: cells.collect(),
    })
}

/// Reads the text scene of a world and spawns it whole.
fn open_from_text(world: &mut World, scene: &Path) -> Result<OpenWorld, SceneError> {
    let document = read_scene(SceneSource::File(scene.to_owned()))?;
    Ok(OpenWorld {
        name: scene.to_string_lossy().into_owned(),
        always_loaded: spawn_document(world, document)?,
        cells: Vec::new(),
    })
}

/// Does the requests for scenes and then those for worlds, and loads and removes the cells
/// of the open worlds.
///
/// It runs in the phase `Input` of every frame.
pub(crate) fn do_scene_and_world_requests(world: &mut World) {
    do_scene_requests(world);
    do_world_requests(world);
}

fn do_world_requests(world: &mut World) {
    let has_work = |worlds: &Worlds| !(worlds.asked.is_empty() && worlds.open.is_empty());
    if !world.get_resource::<Worlds>().is_some_and(has_work) {
        return;
    }
    let Some(mut worlds) = world.remove_resource::<Worlds>() else {
        return;
    };
    for (request, ask) in std::mem::take(&mut worlds.asked) {
        match ask {
            Ask::Open(scene) => worlds.open_now(world, request, &scene),
            Ask::Close => worlds.close_now(world, request),
        }
    }
    if let Some(pack) = worlds.pack.clone() {
        let points = load_points(world);
        let settings = world.get_resource::<WorldLoadSettings>().copied();
        let settings = settings.unwrap_or_default();
        for open in worlds.open.values_mut() {
            cells::keep_near(world, &pack, &open.name, &mut open.cells, &points, settings);
        }
    }
    world.insert_resource(worlds);
}

/// Gives an app the worlds of a game, which are read from `pack` when the game has one,
/// and the settings of their loading, unless the game gave them.
pub(crate) fn add_worlds(app: &mut App, pack: Option<Arc<PackedScenes>>) {
    if app.world().get_resource::<WorldLoadSettings>().is_none() {
        app.insert_resource(WorldLoadSettings::default());
    }
    app.insert_resource(Worlds {
        pack,
        ..Default::default()
    });
}
