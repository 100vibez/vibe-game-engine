//! A world in the form that a game loads in parts (REQ-SCENE-036).

use std::collections::{BTreeMap, HashMap};

use uuid::Uuid;

use super::{Cell, CellOfWorld, GridSettings, ReferenceEffect, WorldHeader, WorldParts};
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
    /// its entities in the order of the scene. A part with a unit that references joined
    /// (REQ-SCENE-040) says which of its entities are put into a world together
    /// ([`RuntimeScene::together`]), so such a unit is one unit for the game too.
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
        let mut together = together(&parts, &cell_of);
        let mut part = |cell: Option<Cell>, entities: Vec<RuntimeEntity>| RuntimeScene {
            id,
            name: name.clone(),
            entities,
            together: together.remove(&cell).unwrap_or_default(),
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
            scenes.push(part(Some(cell), entities));
        }
        Ok(Self {
            header,
            always_loaded: part(None, always_loaded),
            cells: scenes,
            parts,
            warnings: built.warnings,
            kept_as_text: built.kept_as_text,
        })
    }
}

/// The entities whose units are put into a world together, for each part: by its cell,
/// and under `None` for the always loaded part. They are the two entities of each
/// reference that joined units, which are in one part.
fn together(
    parts: &WorldParts,
    cell_of: &HashMap<Uuid, Cell>,
) -> HashMap<Option<Cell>, Vec<(Uuid, Uuid)>> {
    let mut together: HashMap<Option<Cell>, Vec<(Uuid, Uuid)>> = HashMap::new();
    for reference in &parts.references {
        if reference.effect == ReferenceEffect::JoinedUnits {
            let part = cell_of.get(&reference.entity_id).copied();
            let pair = (reference.entity_id, reference.named_id);
            together.entry(part).or_default().push(pair);
        }
    }
    together
}
