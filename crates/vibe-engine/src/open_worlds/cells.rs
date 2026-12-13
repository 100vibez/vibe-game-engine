//! The cells of an open world: which of them the load points of the game want, and their
//! loading and removal (REQ-SCENE-037).

use std::sync::Arc;

use vibe_core::ecs::{With, World};
use vibe_core::{GlobalTransform, Parent, Transform};

use super::remove_spawn;
use crate::math::Vec3;
use crate::packed_scenes::PackedScenes;
use crate::scene::{AxisBox, Cell, CellOfWorld, SceneError, SceneHandle, SceneSpawner};

/// Marks an entity as a load point: the cells of an open world that are near it are in the
/// running world ([`Worlds`](super::Worlds)).
///
/// A game can have any number of load points, and can add, move and remove them at any
/// time. With none, an open world has only its always loaded part.
///
/// The place of a load point is that of its [`Transform`] when it has no parent. Under a
/// parent it is that of its [`GlobalTransform`], which the engine computes late in a frame:
/// the cells then follow one frame behind. An entity without these is no load point, and
/// neither is one at a place that is not a finite number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadPoint;
vibe_core::component!(LoadPoint);

/// How near a load point has to be to a cell for the cell to be in the running world.
///
/// It is a resource. A game gives it with `Game::resource`, or changes it while it runs;
/// the engine reads it in every frame.
///
/// A distance is measured on the ground, from the load point to the box around the content
/// of the cell. The box can reach out of the square of the cell. The distances are those
/// of a cell of level 0. A cell of each level has twice the distances of the level under
/// it, as it has twice the side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldLoadSettings {
    /// A cell is loaded when a load point is nearer to it than this. The default is 128,
    /// the default side of a cell of level 0.
    pub load_distance: f32,
    /// A loaded cell is removed when no load point is nearer to it than `load_distance`
    /// and this together. So a load point that moves to and fro over the load distance
    /// does not load and remove a cell each time. Less than zero is taken as zero. The
    /// default is 16.
    pub remove_margin: f32,
}
vibe_core::resource!(WorldLoadSettings);

impl Default for WorldLoadSettings {
    fn default() -> Self {
        Self {
            load_distance: 128.0,
            remove_margin: 16.0,
        }
    }
}

/// What the running world has of a cell of an open world.
#[derive(Clone, Debug)]
pub enum CellState {
    /// The entities of the cell are not in the running world.
    NotLoaded,
    /// The entities of the cell are in the running world. The handle names their spawn
    /// ([`SceneSpawner::entities`]).
    Loaded(SceneHandle),
    /// The cell could not be read or spawned. It is not tried again while the world is
    /// open.
    Failed(Arc<SceneError>),
}

impl CellState {
    /// Whether the entities of the cell are in the running world.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        matches!(self, Self::Loaded(_))
    }

    /// Whether the cell could not be loaded.
    #[must_use]
    pub fn is_failed(&self) -> bool {
        matches!(self, Self::Failed(_))
    }
}

/// A cell of an open world.
pub(super) struct OpenCell {
    pub of: CellOfWorld,
    pub state: CellState,
}

impl OpenCell {
    pub fn new(of: CellOfWorld) -> Self {
        let state = CellState::NotLoaded;
        Self { of, state }
    }

    /// Removes the entities of the cell from the running world, when it is loaded.
    pub fn remove(self, world: &mut World) {
        if let CellState::Loaded(spawn) = self.state {
            remove_spawn(world, spawn);
        }
    }
}

/// The places of the load points of the game.
pub(super) fn load_points(world: &mut World) -> Vec<Vec3> {
    type Places<'a> = (
        &'a Transform,
        Option<&'a Parent>,
        Option<&'a GlobalTransform>,
    );
    let mut marked = world.query_filtered::<Places, With<LoadPoint>>();
    let places = marked.iter(world).filter_map(|(own, parent, global)| {
        let Some(_) = parent else {
            return Some(own.position);
        };
        global.map(GlobalTransform::position)
    });
    places.filter(|place| place.is_finite()).collect()
}

/// The distance on the ground from a point to a box. It is zero over the box.
fn on_the_ground(point: Vec3, bounds: AxisBox) -> f32 {
    let x = (bounds.min.x - point.x).max(point.x - bounds.max.x);
    let z = (bounds.min.z - point.z).max(point.z - bounds.max.z);
    x.max(0.0).hypot(z.max(0.0))
}

/// The distance on the ground from a box to the nearest of the points. With no point it is
/// infinite.
fn to_the_nearest(points: &[Vec3], bounds: AxisBox) -> f32 {
    let distances = points.iter().map(|point| on_the_ground(*point, bounds));
    distances.fold(f32::INFINITY, f32::min)
}

/// Removes the loaded cells of a world that no load point is near, and then loads the
/// cells that a load point is near, the nearest first.
pub(super) fn keep_near(
    world: &mut World,
    pack: &PackedScenes,
    name: &str,
    cells: &mut [OpenCell],
    points: &[Vec3],
    settings: WorldLoadSettings,
) {
    let load = settings.load_distance;
    let remove = load + settings.remove_margin.max(0.0);
    let mut wanted = Vec::new();
    for (index, cell) in cells.iter_mut().enumerate() {
        let twice = 2f32.powi(cell.of.cell.level as i32);
        let nearest = to_the_nearest(points, cell.of.bounds);
        match cell.state {
            CellState::Loaded(spawn) if nearest >= remove * twice => {
                remove_spawn(world, spawn);
                cell.state = CellState::NotLoaded;
            }
            CellState::NotLoaded if nearest < load * twice => wanted.push((nearest, index)),
            _ => {}
        }
    }
    // Cells at the same distance keep the order of the header.
    wanted.sort_by(|one, other| one.0.total_cmp(&other.0));
    for (_, index) in wanted {
        cells[index].state = load_cell(world, pack, name, cells[index].of.cell);
    }
}

/// Reads a cell from the pack and spawns its entities, as one spawn.
fn load_cell(world: &mut World, pack: &PackedScenes, name: &str, cell: Cell) -> CellState {
    let spawned = pack.cell(name, cell).and_then(|part| {
        let (spawn, warnings) = SceneSpawner::spawn_runtime_part_reporting(world, &part)?;
        for warning in &warnings {
            log::warn!("Scene '{}': {warning}", part.name);
        }
        Ok(spawn)
    });
    match spawned {
        Ok(spawn) => CellState::Loaded(spawn),
        Err(error) => {
            let Cell { level, x, z } = cell;
            log::error!(
                "The cell at level {level}, x {x}, z {z} of the world '{name}' is not \
                 loaded: {error}"
            );
            CellState::Failed(Arc::new(error))
        }
    }
}
