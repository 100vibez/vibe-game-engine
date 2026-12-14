//! A world in the form that a game loads in parts (REQ-SCENE-036).

use std::collections::{BTreeMap, HashMap};

use uuid::Uuid;

use super::{Cell, CellOfWorld, GridSettings, ReferenceEffect, WorldHeader, WorldParts};
use crate::{
    AxisBox, ComponentRegistry, KeptAsText, ModelBoxes, RuntimeEntity, RuntimeScene, SceneDocument,
    SceneError, SceneSources, SpawnWarning,
};

/// What [`BuiltWorld::build`] gives: the runtime scene of a text scene, divided into the
/// part that is always loaded and one part for each cell, and each layer in it, that has
/// content.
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

/// A part of a world that is not always loaded: a cell, with the place of its layer among
/// the layers of the world. The parts of no layer come first in their order.
type PartOfCell = (Option<u32>, Cell);

impl BuiltWorld {
    /// Builds a text scene as a world.
    ///
    /// The scene is divided as [`WorldParts::of`] divides it, and built as
    /// [`RuntimeScene::build`] builds it. Every entity of the runtime scene is in exactly
    /// one part: the part of the cell of its unit, or the always loaded part. A cell has
    /// one part for its units of no layer, and one for those of each layer
    /// (REQ-SCENE-035). Each part has its entities in the order of the scene. A part with
    /// a unit that references joined (REQ-SCENE-040) says which of its entities are put
    /// into a world together ([`RuntimeScene::together`]), so such a unit is one unit for
    /// the game too. The always loaded part says so for each of its entities that names
    /// another of its entities: the two appear in a game together (REQ-SCENE-039), though
    /// each is always loaded for a reason of its own.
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
        let layers = parts.layers().into_iter();
        let layers: Vec<String> = layers.map(|(name, _)| name.to_owned()).collect();
        let (part_of, mut cells) = cells_of(&parts, &layers);
        let (id, name) = (built.scene.id, built.scene.name);
        let mut together = together(&parts, &part_of, built.scene.together);
        let mut always_loaded = Vec::new();
        for entity in built.scene.entities {
            let cell = part_of.get(&entity.id).and_then(|part| cells.get_mut(part));
            match cell {
                Some((_, of_cell)) => of_cell.push(entity),
                None => always_loaded.push(entity),
            }
        }
        let mut part = |of: Option<PartOfCell>, entities: Vec<RuntimeEntity>| RuntimeScene {
            id,
            name: name.clone(),
            entities,
            together: together.remove(&of).unwrap_or_default(),
        };
        let mut of_header = Vec::with_capacity(cells.len());
        let mut scenes = Vec::with_capacity(cells.len());
        for ((layer, cell), (bounds, entities)) in cells {
            of_header.push(CellOfWorld {
                cell,
                layer,
                bounds,
                entities: entities.len() as u32,
            });
            scenes.push(part(Some((layer, cell)), entities));
        }
        Ok(Self {
            header: WorldHeader {
                grid: parts.grid,
                layers,
                cells: of_header,
            },
            always_loaded: part(None, always_loaded),
            cells: scenes,
            parts,
            warnings: built.warnings,
            kept_as_text: built.kept_as_text,
        })
    }
}

/// The parts of the cells of a world, each with the box around its units and with its
/// entities.
type Cells = BTreeMap<PartOfCell, (AxisBox, Vec<RuntimeEntity>)>;

/// The part of each entity of a unit, and the parts of the cells that have a unit, each
/// with the box around its units and still without an entity. `layers` are the names of
/// the layers of the world, in their order.
fn cells_of(parts: &WorldParts, layers: &[String]) -> (HashMap<Uuid, PartOfCell>, Cells) {
    let mut part_of: HashMap<Uuid, PartOfCell> = HashMap::new();
    let mut cells = Cells::new();
    for unit in &parts.units {
        let layer = unit.layer.as_ref();
        let layer = layer.and_then(|name| layers.binary_search(name).ok());
        let part = (layer.map(|place| place as u32), unit.cell);
        part_of.extend(unit.entities.iter().map(|id| (*id, part)));
        let around = cells.entry(part).or_insert((unit.bounds, Vec::new()));
        around.0 = around.0.joined(unit.bounds);
    }
    (part_of, cells)
}

/// The entities whose units are put into a world together, for each part: by its cell and
/// its layer, and under `None` for the always loaded part. In a cell they are the two
/// entities of each reference that joined units, which are in one part. In the always
/// loaded part they are each entity of the part with each entity that a component of it
/// names (REQ-SCENE-039): no unit of that part waits for another. An entity that an always
/// loaded entity names is always loaded too (REQ-SCENE-040). `named` are the pairs of the
/// whole scene, as its runtime scene has them.
fn together(
    parts: &WorldParts,
    part_of: &HashMap<Uuid, PartOfCell>,
    named: Vec<(Uuid, Uuid)>,
) -> HashMap<Option<PartOfCell>, Vec<(Uuid, Uuid)>> {
    let named = named.into_iter();
    let by_always_loaded = named.filter(|(entity, _)| !part_of.contains_key(entity));
    let mut together = HashMap::from([(None, by_always_loaded.collect::<Vec<_>>())]);
    for reference in &parts.references {
        let Some(part) = part_of.get(&reference.entity_id).copied() else {
            continue;
        };
        if reference.effect == ReferenceEffect::JoinedUnits {
            let pair = (reference.entity_id, reference.named_id);
            together.entry(Some(part)).or_default().push(pair);
        }
    }
    together
}
