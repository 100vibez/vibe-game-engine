//! The parts of a world (REQ-SCENE-034): the units that are loaded as one, each in a cell
//! of a grid with levels, and the entities that are always loaded.

mod built;
mod header;
mod references;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use built::BuiltWorld;
pub(crate) use header::WORLD_MARK;
pub use header::{CellOfWorld, WorldHeader, WORLD_HEADER_VERSION};
pub use references::{ReferenceEffect, UnitReference};

use crate::validate::spawned_entities;
use crate::{
    AxisBox, ComponentRegistry, EntityBoxes, EntityData, ModelBoxes, SceneDocument, SceneError,
    SceneSources,
};

/// The grid of a world. It lies on the ground: the axes x and z.
///
/// Level 0 has square cells with the side `cell_side`. Each level has cells of twice the
/// side of the level under it, so with the defaults the cells are 128, 256, 512 and 1024
/// units long. What is larger than a cell of the highest level is always loaded.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GridSettings {
    /// The side of a cell of level 0, in the units of the world. The default is 128.
    pub cell_side: f32,
    /// The number of levels, at least 1. The default is 4.
    pub levels: u32,
}

impl Default for GridSettings {
    fn default() -> Self {
        Self {
            cell_side: 128.0,
            levels: 4,
        }
    }
}

impl GridSettings {
    /// The side of a cell of a level.
    #[must_use]
    pub fn side_of(&self, level: u32) -> f32 {
        (0..level).fold(self.cell_side, |side, _| side * 2.0)
    }

    fn checked(self) -> Result<Self, SceneError> {
        let side = self.cell_side;
        if !(side.is_finite() && side > 0.0) {
            let wrong = format!("the side of a cell is {side}, and has to be more than 0");
            return Err(SceneError::Grid(wrong));
        }
        if self.levels == 0 {
            return Err(SceneError::Grid("the grid has no level".to_owned()));
        }
        Ok(self)
    }

    /// The lowest level whose cells are at least as long as `length`. `None` when the
    /// cells of the highest level are shorter.
    fn level_of(&self, length: f32) -> Option<u32> {
        (0..self.levels).find(|level| length <= self.side_of(*level))
    }
}

/// A cell of the grid of a world: a square on the ground.
///
/// The cell `x`, `z` of a level with the side `s` holds the points from `x * s` up to, and
/// not with, `(x + 1) * s` on the axis x, and the same on z.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Cell {
    /// The level of the grid. Level 0 has the smallest cells.
    pub level: u32,
    /// The place of the cell on the axis x, counted in cells of its level.
    pub x: i32,
    /// The place of the cell on the axis z, counted in cells of its level.
    pub z: i32,
}

/// Entities of a world that are loaded as one: an entity and every entity under it. A
/// unit that references joined (REQ-SCENE-040) is several of these as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// The entity that the others are under. In a joined unit it is the first such entity,
    /// in the order of the scene.
    pub root: Uuid,
    /// The name of that entity.
    pub name: String,
    /// The ids of the entities: the root first, and each entity before those under it, in
    /// the order of the scene. A joined unit has the entities of each of its units in this
    /// way, one unit after the other.
    pub entities: Vec<Uuid>,
    /// The box that holds all of them.
    pub bounds: AxisBox,
    /// The cell of the unit: the one of its level that holds the centre of its box.
    pub cell: Cell,
}

/// Why an entity of a world is always loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhyAlwaysLoaded {
    /// The box of the entity with everything under it is longer, on x or on z, than a cell
    /// of the highest level.
    TooLarge,
    /// The entity is so far from the origin that the grid has no cell for it.
    OutOfTheGrid,
    /// The entity is of a unit that references joined with other units (REQ-SCENE-040),
    /// and the box of the joined unit is longer, on x or on z, than a cell of the highest
    /// level.
    JoinedTooLarge,
    /// A component of an entity that is always loaded names an entity of the unit of this
    /// entity (REQ-SCENE-040).
    NamedByAlwaysLoaded,
}

/// An entity of a world that is always loaded.
///
/// One that is too large or out of the grid is always loaded alone: the entities under it
/// are looked at one by one. A unit that a reference made always loaded is so whole: each
/// of its entities is here, with the same reason.
#[derive(Clone, Debug, PartialEq)]
pub struct AlwaysLoaded {
    /// The id of the entity.
    pub entity: Uuid,
    /// The name of the entity.
    pub name: String,
    /// The box of the entity with everything under it.
    pub bounds: AxisBox,
    /// Why it is always loaded.
    pub why: WhyAlwaysLoaded,
}

/// How the entities of a scene are divided when the scene is a world: into units, each in
/// a cell, and entities that are always loaded. Every entity that is spawned from the
/// scene is in exactly one unit, or is always loaded.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldParts {
    /// The grid that the cells are of.
    pub grid: GridSettings,
    /// The units, in the order of the scene.
    pub units: Vec<Unit>,
    /// The entities that are always loaded: first those that are too large or out of the
    /// grid, in the order of the scene, and then those of the units that a reference made
    /// always loaded, unit by unit.
    pub always_loaded: Vec<AlwaysLoaded>,
    /// Each reference that joined two units or made a unit always loaded (REQ-SCENE-040),
    /// in the order of the scene.
    pub references: Vec<UnitReference>,
}

impl WorldParts {
    /// Divides the entities that are spawned from a text scene.
    ///
    /// Each entity gets its box as [`EntityBoxes::of`] gives it. An entity without a
    /// parent is a unit, with every entity under it, when its box with everything under it
    /// is no longer, on x and on z, than a cell of the highest level of `grid`. One that
    /// is longer is always loaded, alone, and each entity directly under it is looked at
    /// in the same way. So the entity over a unit is always loaded.
    ///
    /// The level of a unit is the lowest whose cells are at least as long as the longer
    /// side of its box, on x and z. The height plays no part.
    ///
    /// Then references are followed (REQ-SCENE-040). A component names an entity with a
    /// text of its data that is the id of an entity that is spawned from the scene
    /// ([`EntityRef`](crate::EntityRef) is written so). When a component of an entity of
    /// one unit names an entity of another unit, the two become one unit, until no
    /// reference goes from one unit to another. The joined unit has a box around both, and
    /// its level and its cell follow from that box. A joined unit that is longer than a
    /// cell of the highest level is always loaded, whole. A reference to an entity that is
    /// always loaded joins nothing. A unit that an entity names that is always loaded
    /// becomes always loaded, whole. [`WorldParts::references`] has each reference that
    /// did one of these.
    ///
    /// The same scene, sources, registry, model files and grid give the same parts.
    ///
    /// # Errors
    ///
    /// [`SceneError::Grid`] for a grid without a level or with a side that is not more
    /// than 0, and the errors of [`EntityBoxes::of`].
    pub fn of(
        scene: &SceneDocument,
        sources: &SceneSources,
        registry: &ComponentRegistry,
        models: &ModelBoxes,
        grid: GridSettings,
    ) -> Result<Self, SceneError> {
        let grid = grid.checked()?;
        let (whole, boxes) = EntityBoxes::with_scene(scene, sources, registry, models)?;
        let spawned = spawned_entities(&whole);
        let mut under: HashMap<Uuid, Vec<&EntityData>> = HashMap::new();
        for entity in &spawned {
            if let Some(parent) = entity.parent {
                under.entry(parent).or_default().push(entity);
            }
        }
        let mut parts = Self {
            grid,
            units: Vec::new(),
            always_loaded: Vec::new(),
            references: Vec::new(),
        };
        // The entities that are still to be looked at, the next one last.
        let roots = spawned.iter().filter(|entity| entity.parent.is_none());
        let mut open: Vec<&EntityData> = roots.rev().copied().collect();
        while let Some(entity) = open.pop() {
            let Some(bounds) = boxes.with_everything_under(entity.id) else {
                continue;
            };
            match cell_of(bounds, &grid) {
                Ok(cell) => parts.units.push(unit(entity, &under, bounds, cell)),
                Err(why) => {
                    parts.always_loaded.push(AlwaysLoaded {
                        entity: entity.id,
                        name: entity.name.clone(),
                        bounds,
                        why,
                    });
                    open.extend(under.get(&entity.id).into_iter().flatten().rev());
                }
            }
        }
        references::join(&mut parts, &spawned, &boxes);
        Ok(parts)
    }
}

/// The cell of a box, or why the grid has none for it.
fn cell_of(bounds: AxisBox, grid: &GridSettings) -> Result<Cell, WhyAlwaysLoaded> {
    let size = bounds.size();
    // A side that is not a number is of a box at no place that a number can name.
    if size.x.is_nan() || size.z.is_nan() {
        return Err(WhyAlwaysLoaded::OutOfTheGrid);
    }
    let level = grid.level_of(size.x.max(size.z));
    let level = level.ok_or(WhyAlwaysLoaded::TooLarge)?;
    let side = grid.side_of(level);
    let center = bounds.center();
    let place = |coordinate: f32| {
        let cell = (coordinate / side).floor();
        let fits = cell >= i32::MIN as f32 && cell < i32::MAX as f32;
        fits.then_some(cell as i32)
    };
    match (place(center.x), place(center.z)) {
        (Some(x), Some(z)) => Ok(Cell { level, x, z }),
        _ => Err(WhyAlwaysLoaded::OutOfTheGrid),
    }
}

/// The unit of an entity: the entity and every entity under it, each after the entity
/// that it is under.
fn unit(
    root: &EntityData,
    under: &HashMap<Uuid, Vec<&EntityData>>,
    bounds: AxisBox,
    cell: Cell,
) -> Unit {
    let (mut entities, mut open) = (Vec::new(), vec![root]);
    while let Some(entity) = open.pop() {
        entities.push(entity.id);
        open.extend(under.get(&entity.id).into_iter().flatten().rev());
    }
    Unit {
        root: root.id,
        name: root.name.clone(),
        entities,
        bounds,
        cell,
    }
}
