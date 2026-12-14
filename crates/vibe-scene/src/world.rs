//! The parts of a world (REQ-SCENE-034): the units that are loaded as one, each in a cell
//! of a grid with levels, and the entities that are always loaded.

mod built;
mod header;
mod layers;
mod marks;
mod references;

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use built::BuiltWorld;
pub(crate) use header::WORLD_MARK;
pub use header::{CellOfWorld, WorldHeader, WORLD_HEADER_VERSION};
pub(crate) use layers::of_entities as layers_of_entities;
pub use layers::InLayer;
pub use marks::AlwaysLoaded;
use marks::Marks;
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
    /// The layer of the unit, when its root names one with the mark [`InLayer`]
    /// (REQ-SCENE-035). A cell has the units of each layer, and those of no layer, apart.
    pub layer: Option<String>,
}

/// Why an entity of a world is always loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhyAlwaysLoaded {
    /// The entity has the mark [`AlwaysLoaded`] (REQ-SCENE-035).
    Marked,
    /// The entity has a component of a type that reaches everywhere, such as a
    /// `DirectionalLight` or a `Skybox` ([`ComponentRegistry::always_loaded`]).
    ReachesEverywhere,
    /// The entity is under one that is always loaded for its mark or for such a component.
    UnderAlwaysLoaded,
    /// The entity has a setting of the scene, such as an `AmbientLight`
    /// ([`ComponentRegistry::register_setting`]), which a game reads when it opens the
    /// world. It is always loaded alone.
    HasSetting,
    /// An entity somewhere under this one is always loaded for its mark, for such a
    /// component or for a setting, and this one is not. It is always loaded alone, so the
    /// entity over that content is in the world whenever the content is.
    OverAlwaysLoaded,
    /// An entity somewhere under this one names a layer, and this one is of no layer. It
    /// is always loaded alone, so the entity over the content of a layer is in the world
    /// when the layer is turned on.
    OverLayer,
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

/// An entity of a world that is always loaded, as the report of the build has it.
///
/// One that is too large, out of the grid, with a setting of the scene, or over an entity
/// that is always loaded for what it has or that names a layer, is always loaded alone:
/// the entities under it are looked at one by one. An entity that is always loaded for
/// its mark, or for a component that reaches everywhere, is so with every entity under
/// it: each of them is here. A unit that a reference made
/// always loaded is so whole: each of its entities is here, with the same reason.
#[derive(Clone, Debug, PartialEq)]
pub struct AlwaysLoadedEntity {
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
    /// The entities that are always loaded: first those that are so for a mark, for a
    /// component, for their size or for their place, each before the entities under it
    /// and otherwise in the order of the scene, and then those of the units that a
    /// reference made always loaded, unit by unit.
    pub always_loaded: Vec<AlwaysLoadedEntity>,
    /// Each reference that joined two units or made a unit always loaded (REQ-SCENE-040),
    /// in the order of the scene.
    pub references: Vec<UnitReference>,
    /// Each entity with an entity that a component of it names, for every such pair of
    /// two entities that are spawned from the scene, in the order of the scene. The build
    /// of a world reads it for the always loaded part ([`BuiltWorld`]).
    pub(crate) named: Vec<(Uuid, Uuid)>,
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
    /// The marks come before the sizes (REQ-SCENE-035). An entity with the mark
    /// [`AlwaysLoaded`], or with a component of a type that reaches everywhere
    /// ([`ComponentRegistry::always_loaded`]), is always loaded, with every entity under
    /// it. An entity with a setting of the scene, and one that has an entity of these
    /// three kinds somewhere under it, is always loaded, alone, and each entity directly
    /// under it is looked at in the same way.
    ///
    /// An entity with the mark [`InLayer`] is a unit of its layer, with every entity under
    /// it. An entity of no layer that has such an entity somewhere under it is always
    /// loaded, alone. The content of a layer is never always loaded: an entity of a layer
    /// that the rules above or the references below would make so stops the build.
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
    /// did one of these. A reference between an entity of a layer and an entity that is
    /// not of that layer stops the build, unless the entity that is named is always
    /// loaded.
    ///
    /// The same scene, sources, registry, model files and grid give the same parts.
    ///
    /// # Errors
    ///
    /// [`SceneError::Grid`] for a grid without a level or with a side that is not more
    /// than 0, [`SceneError::MarkUnderMark`] for a marked entity under a marked entity,
    /// [`SceneError::LayerName`] for a mark of a layer without a name,
    /// [`SceneError::LayerWithoutPlace`] for an entity of a layer that would be always
    /// loaded, [`SceneError::ReferenceOutOfLayer`] for a reference into a layer or out of
    /// it, and the errors of [`EntityBoxes::of`].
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
        let marks = Marks::of(&spawned, registry)?;
        let mut parts = Self {
            grid,
            units: Vec::new(),
            always_loaded: Vec::new(),
            references: Vec::new(),
            named: Vec::new(),
        };
        parts.divide(&spawned, &boxes, &marks)?;
        references::join(&mut parts, &spawned, &boxes)?;
        Ok(parts)
    }

    /// The layers of the world, in the order of their names, each with the number of its
    /// units. A layer is here when a unit is of it.
    #[must_use]
    pub fn layers(&self) -> Vec<(&str, usize)> {
        let mut layers: BTreeMap<&str, usize> = BTreeMap::new();
        for layer in self.units.iter().filter_map(|unit| unit.layer.as_deref()) {
            *layers.entry(layer).or_default() += 1;
        }
        layers.into_iter().collect()
    }

    /// Puts each entity into a unit or among those that are always loaded, by the marks
    /// and by the sizes. `spawned` are the entities in the order of the scene.
    fn divide(
        &mut self,
        spawned: &[&EntityData],
        boxes: &EntityBoxes,
        marks: &Marks,
    ) -> Result<(), SceneError> {
        let mut under: HashMap<Uuid, Vec<&EntityData>> = HashMap::new();
        for entity in spawned {
            if let Some(parent) = entity.parent {
                under.entry(parent).or_default().push(entity);
            }
        }
        // The entities that are still to be looked at, the next one last.
        let roots = spawned.iter().filter(|entity| entity.parent.is_none());
        let mut open: Vec<&EntityData> = roots.rev().copied().collect();
        while let Some(entity) = open.pop() {
            let Some(bounds) = boxes.with_everything_under(entity.id) else {
                continue;
            };
            let always = |entity: &EntityData, why| AlwaysLoadedEntity {
                entity: entity.id,
                name: entity.name.clone(),
                bounds: boxes.with_everything_under(entity.id).unwrap_or(bounds),
                why,
            };
            if let Some(why) = marks.whole(entity.id) {
                let below = with_everything_under(entity, &under).into_iter().skip(1);
                let below = below.map(|entity| always(entity, WhyAlwaysLoaded::UnderAlwaysLoaded));
                self.always_loaded.push(always(entity, why));
                self.always_loaded.extend(below);
                continue;
            }
            let (alone, layer) = (marks.alone(entity.id), marks.layer(entity.id));
            let cell = alone.map_or_else(|| cell_of(bounds, &self.grid), Err);
            if let (Err(why), Some(layer)) = (cell, layer) {
                return Err(layers::without_place(entity.id, &entity.name, layer, why));
            }
            match cell {
                Ok(cell) => {
                    let unit = unit(entity, &under, bounds, cell);
                    let layer = layer.map(str::to_owned);
                    self.units.push(Unit { layer, ..unit });
                }
                Err(why) => {
                    self.always_loaded.push(always(entity, why));
                    open.extend(under.get(&entity.id).into_iter().flatten().rev());
                }
            }
        }
        Ok(())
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

/// An entity and every entity under it, each after the entity that it is under.
fn with_everything_under<'a>(
    root: &'a EntityData,
    under: &HashMap<Uuid, Vec<&'a EntityData>>,
) -> Vec<&'a EntityData> {
    let (mut entities, mut open) = (Vec::new(), vec![root]);
    while let Some(entity) = open.pop() {
        entities.push(entity);
        open.extend(under.get(&entity.id).into_iter().flatten().rev());
    }
    entities
}

/// The unit of an entity: the entity and every entity under it, of no layer.
fn unit(
    root: &EntityData,
    under: &HashMap<Uuid, Vec<&EntityData>>,
    bounds: AxisBox,
    cell: Cell,
) -> Unit {
    let entities = with_everything_under(root, under);
    Unit {
        root: root.id,
        name: root.name.clone(),
        entities: entities.into_iter().map(|entity| entity.id).collect(),
        bounds,
        cell,
        layer: None,
    }
}
