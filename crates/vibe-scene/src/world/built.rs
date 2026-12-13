//! A world in the form that a game loads in parts (REQ-SCENE-036).

use std::collections::{BTreeMap, HashMap};

use uuid::Uuid;

use super::{Cell, CellOfWorld, GridSettings, WorldHeader, WorldParts};
use crate::{
    AxisBox, ComponentRegistry, KeptAsText, ModelBoxes, RuntimeEntity, RuntimeScene, SceneDocument,
    SceneError, SceneSources, SpawnWarning,
};

/// What [`BuiltWorld::build`] gives: the runtime scene of a text scene, divided into the
/// part that is always loaded and one part for each cell that has content.
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltWorld {
    /// Where the content is. A game reads it before it loads a cell.
    pub header: WorldHeader,
    /// The entities that are always loaded.
    pub always_loaded: RuntimeScene,
    /// The entities of each cell: one runtime scene for each cell of the header, in its
    /// order. An entity without a parent in its own cell has its parent in the always
    /// loaded part.
    pub cells: Vec<RuntimeScene>,
    /// The units and the entities that are always loaded, with the reason for each.
    pub parts: WorldParts,
    /// What the spawner would report for the text scene, as
    /// [`BuiltScene::warnings`](crate::BuiltScene::warnings).
    pub warnings: Vec<SpawnWarning>,
    /// The components whose type has a binary encoding and that are carried as text.
    pub kept_as_text: Vec<KeptAsText>,
}

impl BuiltWorld {
    /// Builds a text scene as a world.
    ///
    /// The scene is divided as [`WorldParts::of`] divides it, and built as
    /// [`RuntimeScene::build`] builds it. Every entity of the runtime scene is in exactly
    /// one part: the part of the cell of its unit, or the always loaded part. Each part has
    /// its entities in the order of the scene.
    ///
    /// The same scene, sources, registry, model files and grid give the same world.
    ///
    /// # Errors
    ///
    /// Those of [`WorldParts::of`] and of [`RuntimeScene::build`].
    pub fn build(
        scene: &SceneDocument,
        sources: &SceneSources,
        registry: &ComponentRegistry,
        models: &ModelBoxes,
        grid: GridSettings,
    ) -> Result<Self, SceneError> {
        let parts = WorldParts::of(scene, sources, registry, models, grid)?;
        let built = RuntimeScene::build(scene, sources, registry)?;
        let mut cell_of: HashMap<Uuid, Cell> = HashMap::new();
        let mut cells: BTreeMap<Cell, (AxisBox, Vec<RuntimeEntity>)> = BTreeMap::new();
        for unit in &parts.units {
            cell_of.extend(unit.entities.iter().map(|id| (*id, unit.cell)));
            let around = cells.entry(unit.cell).or_insert((unit.bounds, Vec::new()));
            around.0 = around.0.joined(unit.bounds);
        }
        let (id, name) = (built.scene.id, built.scene.name);
        let mut always_loaded = Vec::new();
        for entity in built.scene.entities {
            let cell = cell_of.get(&entity.id).and_then(|cell| cells.get_mut(cell));
            match cell {
                Some((_, of_cell)) => of_cell.push(entity),
                None => always_loaded.push(entity),
            }
        }
        let part = |entities: Vec<RuntimeEntity>| RuntimeScene {
            id,
            name: name.clone(),
            entities,
        };
        let mut header = WorldHeader {
            grid: parts.grid,
            cells: Vec::with_capacity(cells.len()),
        };
        let mut scenes = Vec::with_capacity(cells.len());
        for (cell, (bounds, entities)) in cells {
            header.cells.push(CellOfWorld {
                cell,
                bounds,
                entities: entities.len() as u32,
            });
            scenes.push(part(entities));
        }
        Ok(Self {
            header,
            always_loaded: part(always_loaded),
            cells: scenes,
            parts,
            warnings: built.warnings,
            kept_as_text: built.kept_as_text,
        })
    }
}
