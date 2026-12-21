//! Worlds in a pack of scenes (REQ-SCENE-036): a header, the part that is always loaded,
//! and one part for each cell, and each layer in it, that has content.

use vibe_scene::{
    BuiltWorld, Cell, ComponentRegistry, KeptAsText, ModelBoxes, RuntimeScene, SceneSources,
    SpawnWarning, WorldHeader, WorldParts,
};

use super::units::{part_units, PartUnits, UnitPart};
use super::{Entries, ScenePackError, ScenePackSettings};

/// What the build step found in one world.
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltWorldReport {
    /// The name of the text scene, in its one spelling. The pack has the header of the
    /// world under it.
    pub name: String,
    /// What the spawner would report for the text scene.
    pub warnings: Vec<SpawnWarning>,
    /// The components that are carried as text though their type has a binary encoding.
    pub kept_as_text: Vec<KeptAsText>,
    /// The header that the pack has: the grid, the names of the layers, and each cell
    /// with content.
    pub header: WorldHeader,
    /// Each unit with its box, its level, its cell and its layer, and each entity that is
    /// always loaded with the reason (REQ-SCENE-034). [`WorldParts::layers`] has each
    /// layer with the number of its units (REQ-SCENE-035).
    pub parts: WorldParts,
}

/// The name under which a pack has the part of a world that is always loaded.
pub(super) fn always_loaded_name(world: &str) -> String {
    format!("{world}/always.vscene")
}

/// The name under which a pack has the content of a cell of a world: that of no layer,
/// or that of the layer with a place among the layers of the header. A layer is named by
/// its place, so the name of a layer can be any text.
pub(super) fn cell_name(world: &str, layer: Option<u32>, cell: Cell) -> String {
    let Cell { level, x, z } = cell;
    match layer {
        Some(layer) => format!("{world}/layers/{layer}/cells/{level}/{x}_{z}.vscene"),
        None => format!("{world}/cells/{level}/{x}_{z}.vscene"),
    }
}

/// Builds the world of one name and adds its header and its parts to the entries of the
/// pack, and the units of each part to `units`.
pub(super) fn build(
    name: &str,
    sources: &SceneSources,
    registry: &ComponentRegistry,
    settings: &ScenePackSettings,
    (entries, units): (&mut Entries, &mut Vec<PartUnits>),
) -> Result<BuiltWorldReport, ScenePackError> {
    let failed = |error| ScenePackError::Scene {
        scene: name.to_owned(),
        error,
    };
    let no_models = ModelBoxes::new(|_| {
        let why = "the build has nothing that reads a model file: the setting `models` is empty";
        Err(why.to_owned())
    });
    let models = settings.models.as_ref().unwrap_or(&no_models);
    let scene = sources.read(name).map_err(failed)?;
    let world = BuiltWorld::build(&scene, sources, registry, models, settings.grid);
    let world = world.map_err(failed)?;
    entries.add(name.to_owned(), world.header.to_bytes().map_err(failed)?)?;
    let cells = world.header.cells.iter().map(|cell| {
        let part = UnitPart::Cell {
            cell: cell.cell,
            layer: cell.layer,
        };
        (cell_name(name, cell.layer, cell.cell), part)
    });
    let parts: Vec<((String, UnitPart), RuntimeScene)> =
        [(always_loaded_name(name), UnitPart::AlwaysLoaded)]
            .into_iter()
            .chain(cells)
            .zip([world.always_loaded].into_iter().chain(world.cells))
            .collect();
    for ((entry, part), scene) in parts {
        units.push(part_units(name, entry.clone(), part, &scene).map_err(failed)?);
        entries.add(entry, scene.to_bytes().map_err(failed)?)?;
        entries.scenes.push(scene);
    }
    Ok(BuiltWorldReport {
        name: name.to_owned(),
        warnings: world.warnings,
        kept_as_text: world.kept_as_text,
        header: world.header,
        parts: world.parts,
    })
}
