//! The cells of an open world: which of them the load points of the game want, and their
//! loading and removal (REQ-SCENE-037).

use std::sync::Arc;
use std::time::Duration;

use vibe_core::ecs::{With, World};
use vibe_core::{GlobalTransform, Parent, Transform};

use super::layers::Layer;
use super::parts::Part;
use crate::math::Vec3;
use crate::scene::{AxisBox, CellOfWorld, SceneError, SceneHandle};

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

/// How near a load point has to be to a cell for the cell to be in the running world, and
/// how much of a frame the engine may use to put loaded content there.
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
    /// The time that the engine may spend in one frame on putting the units of parts that
    /// were read into the running world. It puts units, one after another, until this time
    /// is used, and at least one, so with a budget of zero one unit appears in each frame.
    /// A unit is not divided: one that takes longer than the budget still appears whole.
    /// The default is 2 milliseconds.
    pub budget: Duration,
}
vibe_core::resource!(WorldLoadSettings);

impl Default for WorldLoadSettings {
    fn default() -> Self {
        Self {
            load_distance: 128.0,
            remove_margin: 16.0,
            budget: Duration::from_millis(2),
        }
    }
}

/// What the running world has of a cell of an open world.
#[derive(Clone, Debug)]
pub enum CellState {
    /// The entities of the cell are not in the running world.
    NotLoaded,
    /// The cell is being read, or its units are being put into the running world. Some of
    /// its units can be there already.
    Loading,
    /// The entities of the cell are in the running world. The handle names their spawn
    /// ([`SceneSpawner::entities`](crate::scene::SceneSpawner::entities)).
    Loaded(SceneHandle),
    /// The cell could not be read or spawned. Nothing of it is in the running world, and
    /// it stays failed until [`Worlds::retry_cell`](super::Worlds::retry_cell) or close.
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
    pub part: Part,
    /// The distance on the ground from the content of the cell to the nearest load point,
    /// as the last frame found it.
    pub nearest: f32,
}

impl OpenCell {
    pub fn new(of: CellOfWorld) -> Self {
        Self {
            of,
            part: Part::NotLoaded,
            nearest: f32::INFINITY,
        }
    }

    pub fn state(&self) -> CellState {
        match &self.part {
            Part::NotLoaded => CellState::NotLoaded,
            Part::Reading(_) | Part::Putting(_) => CellState::Loading,
            Part::Loaded(spawn) => CellState::Loaded(*spawn),
            Part::Failed(error) => CellState::Failed(Arc::clone(error)),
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

/// Finds the distance from each cell of a world to the nearest load point. Takes out the
/// cells that no load point is near, and those of a layer that is off: a loaded cell is
/// removed, and one that is on its way is dropped. Gives the cells that are not loaded and
/// that a load point is near, the nearest first, by their places among the cells. A cell
/// of a layer that is off is not among them.
pub(super) fn keep_near(
    world: &mut World,
    cells: &mut [OpenCell],
    layers: &[Layer],
    points: &[Vec3],
    settings: WorldLoadSettings,
) -> Vec<usize> {
    let load = settings.load_distance;
    let remove = load + settings.remove_margin.max(0.0);
    let mut wanted = Vec::new();
    for (index, cell) in cells.iter_mut().enumerate() {
        let twice = 2f32.powi(cell.of.cell.level as i32);
        cell.nearest = to_the_nearest(points, cell.of.bounds);
        let is_on = |layer: u32| layers.get(layer as usize).is_some_and(|layer| layer.on);
        if !cell.of.layer.is_none_or(is_on) {
            cell.part.remove(world);
            continue;
        }
        match cell.part {
            Part::NotLoaded if cell.nearest < load * twice => wanted.push(index),
            Part::NotLoaded | Part::Failed(_) => {}
            _ if cell.nearest >= remove * twice => cell.part.remove(world),
            _ => {}
        }
    }
    // Cells at the same distance keep the order of the header.
    wanted.sort_by(|one, other| cells[*one].nearest.total_cmp(&cells[*other].nearest));
    wanted
}
