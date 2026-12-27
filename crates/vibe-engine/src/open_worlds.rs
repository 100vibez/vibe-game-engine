//! A running game opens a world, and the engine keeps the cells near the load points of the
//! game in the running world (REQ-SCENE-037). The parts of a world are read off the main
//! thread and put into the running world within a budget for each frame (REQ-SCENE-039).

mod cells;
mod holding;
mod in_background;
mod layers;
mod loading;
mod parts;
mod reading;
mod removal;
mod staging;
mod text;
pub(crate) use removal::queue_scene;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vibe_core::ecs::World;
use vibe_core::App;

use crate::asset_identities::place_of_scene;
use crate::packed_scenes::PackedScenes;
use crate::scene::{Cell, SceneError, SceneHandle};
use crate::scene_settings::settle;
use crate::scenes::{do_scene_requests, SceneRequest};
use cells::OpenCell;
pub use cells::{CellState, LoadPoint, WorldLoadSettings};
pub(crate) use holding::{begin_first, quieten, withhold_input};
pub(crate) use holding::{HeldScene, KeepsPictures, Missing, PictureWanted};
use in_background::SceneOnItsWay;
pub(crate) use in_background::{
    drop_from_background, in_background, load_in_background, load_text_in_background,
};
pub use layers::LayerState;
use layers::{Layer, LayersOfText};
use parts::Part;
use reading::{ReadId, Reader, What};
pub(crate) use staging::SceneHandovers;
pub use staging::Staged;
pub(crate) use text::TextRead;

/// One request to open a world. [`Worlds::open`] returns it, and [`Worlds::state`] says
/// what became of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorldRequest(u64);

/// What became of a request to open a world.
#[derive(Clone, Debug)]
pub enum WorldState {
    /// The world is not open yet: the engine has not come to the request, or the always
    /// loaded part of the world is being read or put into the running world.
    Waiting,
    /// The world is open: its always loaded part is in the running world. The handle names
    /// the spawn of that part ([`SceneSpawner::entities`](crate::scene::SceneSpawner::entities)).
    Open(SceneHandle),
    /// The world could not be read or its always loaded part could not be spawned.
    /// Nothing of it is in the running world.
    Failed(Arc<SceneError>),
    /// A packed world is shedding its remaining units, cells before parents.
    Closing,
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
    /// The path of the text scene of the world, and the layers that are on from the start.
    Open(PathBuf, Vec<String>),
    Close,
    Cancel,
}

/// A world that is open, or on its way to it.
struct OpenWorld {
    /// The name of the world in the pack.
    name: String,
    always_loaded: Part,
    /// The cells that have content, in the order of the header of the world. There are
    /// none before the header is read, and none for a world that was opened from its text
    /// scene.
    cells: Vec<OpenCell>,
    /// A failed cell was cleared since the last check, possibly in an off layer.
    retry_pending: bool,
    /// The layers of the world, in the order of its header. Before the header is read,
    /// they are the layers that the request named.
    layers: Vec<Layer>,
    /// For a world with layers that was opened from its text scene: the content of the
    /// layers.
    text: Option<LayersOfText>,
}

/// The worlds of a running game: a system asks here for a world to be opened and for an
/// open world to be closed, and reads what is loaded of it.
///
/// A world is a scene that the build step divided into cells
/// ([`ScenePackSettings::worlds`](crate::ScenePackSettings::worlds)). The game names it by
/// the path of its text scene. An open world has its always loaded part in the running
/// world, and the cells that are near a [`LoadPoint`] of the game
/// ([`WorldLoadSettings`]).
///
/// **Loading does not stop a frame.** The always loaded part and each cell are read from
/// the pack and decoded on another thread, and frames go on meanwhile. Once in a frame, in
/// the phase `Input`, after the requests for scenes ([`Scenes`](crate::Scenes)) and before
/// the systems of the game run, the engine puts units of the parts that were read into
/// the running world, until the budget of the frame is used
/// ([`WorldLoadSettings::budget`]). A unit is an entity with everything under it, as the
/// build step made it. Two of these are one unit when a component of the one names an
/// entity of the other ([`EntityRef`](crate::scene::EntityRef)), in a cell and in the
/// always loaded part. A unit appears whole: no system sees a part of a unit, and no
/// entity appears between two systems of one frame. A cell is [`CellState::Loaded`] in
/// the frame in which its last unit appears, and a world is [`WorldState::Open`] in the
/// frame in which the last unit of its always loaded part appears. The cells of a world
/// are loaded once it is open.
///
/// Cells are read in the order of their distance to a load point, the nearest first, and
/// of the cells that were read the nearest gets its units first.
///
/// The entities of a cell are one spawn, with a handle of its own ([`CellState::Loaded`]).
/// A cell that is removed takes its entities that are alive with it, wherever the game
/// moved them. An entity that the game made in code stays. A cell that no load point is
/// near any more before it is loaded is dropped: its units that appeared are removed, and
/// the others never appear. A cell that is loaded again is as the build made it: what the
/// game changed in it is not kept.
///
/// A cell that cannot be read or spawned is written to the log once. Its state is
/// [`CellState::Failed`] until the game calls [`Worlds::retry_cell`] or closes the world.
/// Other cells continue loading.
///
/// **Layers.** An entity of a world puts itself and everything under it into a layer with
/// the mark [`InLayer`](crate::scene::InLayer). A layer is off when its world is opened,
/// unless the request names it ([`Worlds::open_with_layers`]): none of its content is in
/// the running world, and no entry of it is read from the pack. A system turns a layer on
/// and off by its name ([`Worlds::turn_layer_on`], [`Worlds::turn_layer_off`]), and reads
/// what became of it ([`Worlds::layer`]). The engine comes to it once in a frame, with the
/// cells. A layer that is on has its content in a cell loaded and removed as the other
/// content of the cell is, as a spawn of its own. A layer that is turned off has its
/// content removed before the systems of the next frame run.
///
/// A game without a pack of scenes (`Game::scene_pack`) opens a world from its text scene.
/// The scene is then read and spawned in one frame, whole but for the content of its
/// layers, the world has no cells, and load points have no effect. A layer that is on is
/// spawned whole from the text scene, in the frame in which the engine comes to it.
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
    /// The worlds that are open, and those that are on their way to it.
    open: BTreeMap<WorldRequest, OpenWorld>,
    closing: BTreeMap<WorldRequest, String>,
    removing: std::collections::VecDeque<removal::Removal>,
    place_next: bool,
    /// The pack that worlds are read from. `None` reads their text scenes.
    pack: Option<Arc<PackedScenes>>,
    reader: Reader,
    /// What each read that the thread has is for: a world, and for a cell its place among
    /// the cells of the world.
    reads: HashMap<ReadId, (WorldRequest, Option<usize>)>,
    /// The scenes that are loaded in the background and are not loaded yet
    /// ([`Scenes::load_in_background`](crate::Scenes::load_in_background)).
    scenes: BTreeMap<SceneRequest, SceneOnItsWay>,
    /// The world that the game starts with (`Game::world`, REQ-SCENE-053).
    initial: Option<WorldRequest>,
}
vibe_core::resource!(Worlds);

impl Worlds {
    /// Asks for a world to be opened, by the path of its text scene. Every layer of the
    /// world is off.
    pub fn open(&mut self, scene: impl Into<PathBuf>) -> WorldRequest {
        self.open_with_layers(scene, std::iter::empty::<String>())
    }

    /// Asks for a world to be opened as [`Worlds::open`] does, with the layers of these
    /// names on from the start. A name that the world does not have fails the request
    /// ([`SceneError::NoSuchLayer`]), and nothing of the world is in the running world.
    pub fn open_with_layers<L: Into<String>>(
        &mut self,
        scene: impl Into<PathBuf>,
        on: impl IntoIterator<Item = L>,
    ) -> WorldRequest {
        self.next += 1;
        let request = WorldRequest(self.next);
        self.states.insert(request, WorldState::Waiting);
        let on = on.into_iter().map(Into::into).collect();
        self.asked.push((request, Ask::Open(scene.into(), on)));
        request
    }

    /// The request of the world that the game starts with, named by
    /// [`Game::world`](crate::Game::world): the first request of this resource. A startup
    /// system finds it [`WorldState::Waiting`], with no entity of the world in the running
    /// world: the engine comes to it in the first frame, as it does to a world that the
    /// first startup system opens. `None` for a game that names no world (REQ-SCENE-053).
    ///
    /// A world that cannot be opened makes the request [`WorldState::Failed`], and the
    /// engine inserts [`InitialSceneError`](crate::InitialSceneError) with the same error in that frame, before the
    /// systems of the game run.
    #[must_use]
    pub fn initial(&self) -> Option<WorldRequest> {
        self.initial
    }

    /// Asks for an open world to be closed: its always loaded part and every loaded cell
    /// are removed. Packed worlds close within the shared budget. A new opening
    /// of that entry waits for the frame after [`WorldState::Closed`]. Closing
    /// the waiting request cancels it. Text worlds close immediately at dispatch.
    pub fn close(&mut self, world: WorldRequest) {
        let queued = self.asked.iter_mut().find(|(id, _)| *id == world);
        if let (Some(_), Some((_, ask))) = (&self.pack, queued) {
            if matches!(ask, Ask::Open(..)) {
                *ask = Ask::Cancel;
            }
            return;
        }
        self.asked.push((world, Ask::Close));
    }

    /// What became of a request. A request that this resource did not give is
    /// [`WorldState::Closed`].
    #[must_use]
    pub fn state(&self, world: WorldRequest) -> WorldState {
        let state = self.states.get(&world).cloned();
        state.unwrap_or(WorldState::Closed)
    }

    /// The cells of an open world that have content of no layer, each with its state, in
    /// the order of their level, then x, then z. Empty for a world that is not open, and for one that
    /// was opened from its text scene.
    #[must_use]
    pub fn cells(&self, world: WorldRequest) -> Vec<(Cell, CellState)> {
        let cells = self.open.get(&world).map(|open| open.cells.iter());
        let cells = cells.into_iter().flatten();
        let cells = cells.filter(|cell| cell.of.layer.is_none());
        cells.map(|cell| (cell.of.cell, cell.state())).collect()
    }

    /// The state of one cell of an open world: of its content of no layer.
    /// [`CellState::NotLoaded`] for a cell without such content and for a world that is
    /// not open.
    #[must_use]
    pub fn cell(&self, world: WorldRequest, cell: Cell) -> CellState {
        let cells = self.open.get(&world).map(|open| open.cells.iter());
        let is_it = |known: &&OpenCell| known.of.cell == cell && known.of.layer.is_none();
        let found = cells.and_then(|mut cells| cells.find(is_it));
        found.map_or(CellState::NotLoaded, OpenCell::state)
    }

    /// Whether the world is open and none of its cells is loading: every cell that a load
    /// point was near when the engine last looked is in the running world, or failed,
    /// with the content of every layer that is on. A game waits for this before it shows
    /// a place.
    ///
    /// The engine looks once in a frame, before the systems of the game. So a load point
    /// that a system moves counts from the next frame on. A layer that a system turned on
    /// counts at once: the world is not ready until the engine has looked at the layer.
    /// Clearing a failure with [`Worlds::retry_cell`] also waits for the next check,
    /// even if the layer is off.
    #[must_use]
    pub fn is_ready(&self, world: WorldRequest) -> bool {
        let Some(open) = self.open.get(&world) else {
            return false;
        };
        let is_open = matches!(open.always_loaded, Part::Loaded(_));
        let is_loading = open.cells.iter().any(|cell| cell.loading());
        is_open && !open.retry_pending && !is_loading && !open.has_unseen_layer()
    }

    /// Starts to open a world. From a pack, its header and its always loaded part are
    /// given to the thread. Without a pack, its text scene is read and spawned here.
    fn open_now(
        &mut self,
        world: &mut World,
        request: WorldRequest,
        scene: &Path,
        on: Vec<String>,
    ) {
        let scene = match place_of_scene(world, scene.to_owned(), self.pack.is_some()) {
            Ok(scene) => scene,
            Err(error) => return self.fail(world, request, &scene.to_string_lossy(), error),
        };
        let scene = scene.as_path();
        let mut open = OpenWorld {
            name: scene.to_string_lossy().into_owned(),
            always_loaded: Part::NotLoaded,
            cells: Vec::new(),
            retry_pending: false,
            layers: on.into_iter().map(Layer::on).collect(),
            text: None,
        };
        if let Some(pack) = &self.pack {
            open.name = vibe_assets::AssetPath::new(scene.to_string_lossy())
                .as_str()
                .to_owned();
            if self.closing.values().any(|name| *name == open.name) {
                let on = open.layers.into_iter().map(|layer| layer.name).collect();
                self.asked.push((request, Ask::Open(scene.to_owned(), on)));
                return;
            }
            let read = self.reader.send(pack, What::World(scene.to_owned()));
            self.reads.insert(read, (request, None));
            open.always_loaded = Part::Reading(read);
        } else {
            match open.open_from_text(world, request, scene) {
                Ok(spawn) => self.states.insert(request, WorldState::Open(spawn)),
                Err(error) => return self.fail(world, request, &open.name, error),
            };
        }
        self.open.insert(request, open);
    }

    /// Notes that a world is not opened, and takes out what is there of it.
    fn fail(&mut self, world: &mut World, request: WorldRequest, name: &str, error: SceneError) {
        log::error!("The world '{name}' is not opened: {error}");
        if let Some(mut open) = self.open.remove(&request) {
            open.always_loaded.remove(world);
        }
        self.failed(world, request, name, Arc::new(error));
    }

    /// Makes the request failed. The failure of the world that the game starts with is
    /// also the resource [`InitialSceneError`](crate::InitialSceneError).
    fn failed(
        &mut self,
        world: &mut World,
        request: WorldRequest,
        name: &str,
        error: Arc<SceneError>,
    ) {
        if self.initial == Some(request) {
            crate::first_scene::failed(world, name, Arc::clone(&error));
        }
        self.states.insert(request, WorldState::Failed(error));
    }

    /// Whether a world is open.
    pub(crate) fn has_open(&self) -> bool {
        self.states.values().any(WorldState::is_open)
    }

    /// Whether a world is open, or on its way. One that is being closed is not.
    pub(crate) fn is_open(&self, world: WorldRequest) -> bool {
        self.open.contains_key(&world)
    }

    fn close_now(&mut self, world: &mut World, request: WorldRequest) {
        if self.pack.is_some() {
            if let Some(open) = self.open.get(&request) {
                self.closing.insert(request, open.name.clone());
                self.states.insert(request, WorldState::Closing);
                return;
            }
            if self.closing.contains_key(&request) {
                return;
            }
        }
        let Some(mut open) = self.open.remove(&request) else {
            log::warn!("A world that is not open was asked to be closed");
            return;
        };
        // The cells and the layers first: an entity of these can be under one of the
        // always loaded part.
        open.remove_layers_of_text(world);
        for cell in &mut open.cells {
            cell.part.remove(world);
        }
        open.always_loaded.remove(world);
        self.states.insert(request, WorldState::Closed);
    }
}

fn settings_of(world: &World) -> WorldLoadSettings {
    let settings = world.get_resource::<WorldLoadSettings>().copied();
    settings.unwrap_or_default()
}

/// Does the requests for scenes and then those for worlds, and loads and removes the cells
/// of the open worlds.
///
/// It runs in the phase `Input` of every frame.
pub(crate) fn do_scene_and_world_requests(world: &mut World) {
    do_scene_requests(world);
    do_world_requests(world);
    settle(world);
    holding::go_on(world);
}

fn do_world_requests(world: &mut World) {
    let has_work = |worlds: &Worlds| {
        !(worlds.asked.is_empty()
            && worlds.open.is_empty()
            && worlds.scenes.is_empty()
            && worlds.removing.is_empty())
    };
    if !world.get_resource::<Worlds>().is_some_and(has_work) {
        return;
    }
    let Some(mut worlds) = world.remove_resource::<Worlds>() else {
        return;
    };
    for (request, ask) in std::mem::take(&mut worlds.asked) {
        match ask {
            Ask::Open(scene, on) => worlds.open_now(world, request, &scene, on),
            Ask::Close => worlds.close_now(world, request),
            Ask::Cancel => {
                worlds.states.insert(request, WorldState::Closed);
            }
        }
    }
    if let Some(pack) = worlds.pack.clone() {
        worlds.prepare_removals(world);
        worlds.take_what_was_read(world);
        worlds.put_units(world, settings_of(world).budget);
        // After the units: a world that opened in this frame asks for its cells in it,
        // so that it is not ready before they are loaded.
        worlds.finish_closes();
        worlds.keep_near(world, &pack);
    } else {
        let open = worlds.open.values_mut();
        open.for_each(|open| open.keep_layers_of_text(world));
        // Text scenes in the background are read on the thread too (ADR-0166).
        worlds.take_what_was_read(world);
        worlds.put_units(world, settings_of(world).budget);
    }
    worlds.advance_staged(world);
    world.insert_resource(worlds);
}

/// Gives an app the worlds of a game, which are read from `pack` when the game has one,
/// and the settings of their loading, unless the game gave them. `initial` is the world
/// that the game starts with: its request is the first one.
pub(crate) fn add_worlds(app: &mut App, pack: Option<Arc<PackedScenes>>, initial: Option<PathBuf>) {
    if app.world().get_resource::<WorldLoadSettings>().is_none() {
        app.insert_resource(WorldLoadSettings::default());
    }
    let mut worlds = Worlds {
        pack,
        ..Default::default()
    };
    let request = initial.map(|scene| worlds.open(scene));
    worlds.initial = request;
    app.insert_resource(worlds);
}
