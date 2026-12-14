//! An entity of a world can be marked as always loaded, or name a layer (REQ-SCENE-035):
//! what the build step makes of the mark "always loaded" (`dividing`), how that mark is
//! written and what a game gets of it (`written`), what the build step makes of a layer
//! (`layers`), and how a layer is written and spawned (`layers_written`). The grid of the
//! tests has cells of 10, 20 and 40 units.

mod dividing;
mod layers;
mod layers_written;
mod written;

use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_core::Transform;
use vibe_scene::{
    BuiltWorld, Cell, ComponentData, ComponentRegistry, EntityData, EntityRef, GridSettings,
    ModelBoxes, SceneDocument, SceneError, SceneSources, WhyAlwaysLoaded, WorldParts,
};

const HUT: &str = "props/hut.vscene";
const WALLS: u128 = 11;
const OWL: u128 = 12;

const GRID: GridSettings = GridSettings {
    cell_side: 10.0,
    levels: 3,
};

/// A component type of a game that reaches everywhere.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Weather {
    rain: f32,
}
vibe_core::component!(Weather);

/// A lock that a key opens: a component that names another entity.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Lock {
    key: EntityRef,
}
vibe_core::component!(Lock);

fn registry() -> ComponentRegistry {
    let mut registry = ComponentRegistry::with_builtins();
    registry.register::<Weather>("Weather");
    registry.always_loaded::<Weather>();
    registry.register::<Lock>("Lock");
    registry
}

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

/// An entity with nothing, at a place on the ground.
fn point(number: u128, name: &str, x: f32, z: f32) -> EntityData {
    let mut entity = EntityData::with_id(id(number), name);
    entity.transform = Transform::from_xyz(x, 0.0, z);
    entity
}

fn with(entity: EntityData, name: &str, data: Value) -> EntityData {
    entity.with_component(name, ComponentData::from(data))
}

/// The mark on an entity, as a text scene has it.
fn marked(entity: EntityData) -> EntityData {
    with(entity, "AlwaysLoaded", json!({}))
}

/// The mark of a layer on an entity, as a text scene has it.
fn in_layer(entity: EntityData, layer: &str) -> EntityData {
    with(entity, "InLayer", json!({ "name": layer }))
}

/// A cube with its middle at a place on the ground.
fn block(number: u128, name: &str, x: f32, z: f32, lengths: [f32; 3]) -> EntityData {
    let mut block = point(number, name, x, z);
    block.transform = block.transform.with_scale(Vec3::from(lengths));
    with(block, "Mesh", json!({ "source": { "Primitive": "Cube" } }))
}

fn scene(entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new("World");
    scene.entities = entities;
    scene
}

/// A hut: walls, and an owl under them that is marked.
fn sources() -> SceneSources {
    SceneSources::new(|path| {
        if path != HUT {
            return Err(SceneError::Io(std::io::ErrorKind::NotFound.into()));
        }
        let mut hut = SceneDocument::new("Hut");
        hut.entities = vec![
            point(WALLS, "Walls", 0.0, 0.0),
            marked(point(OWL, "Owl", 0.0, 0.0)).with_parent(id(WALLS)),
        ];
        Ok(hut)
    })
}

fn built_with(scene: &SceneDocument, registry: &ComponentRegistry) -> BuiltWorld {
    let models = ModelBoxes::new(|file| Err(format!("{file} is not there")));
    let built = BuiltWorld::build(scene, &sources(), registry, &models, GRID);
    built.expect("the world is built")
}

fn built(entities: Vec<EntityData>) -> BuiltWorld {
    built_with(&scene(entities), &registry())
}

fn parts(entities: Vec<EntityData>) -> WorldParts {
    built(entities).parts
}

fn failed(entities: Vec<EntityData>) -> SceneError {
    let models = ModelBoxes::new(|file| Err(format!("{file} is not there")));
    let parts = WorldParts::of(&scene(entities), &sources(), &registry(), &models, GRID);
    parts.expect_err("the world is not divided")
}

fn cell(level: u32, x: i32, z: i32) -> Cell {
    Cell { level, x, z }
}

/// Each unit as the names of its entities, with its cell.
fn units(built: &BuiltWorld) -> Vec<(Vec<String>, Cell)> {
    let name = |id: &Uuid| name_of(built, *id);
    let units = built.parts.units.iter();
    units
        .map(|unit| (unit.entities.iter().map(name).collect(), unit.cell))
        .collect()
}

/// The name of an entity of a built world.
fn name_of(built: &BuiltWorld, id: Uuid) -> String {
    let parts = std::iter::once(&built.always_loaded).chain(&built.cells);
    let mut entities = parts.flat_map(|part| part.entities.iter());
    let found = entities.find(|entity| entity.id == id);
    found.expect("the world has the entity").name.clone()
}

/// The entities that are always loaded, by name, each with the reason.
fn always(parts: &WorldParts) -> Vec<(&str, WhyAlwaysLoaded)> {
    let entities = parts.always_loaded.iter();
    entities
        .map(|entity| (entity.name.as_str(), entity.why))
        .collect()
}

/// The names of the entities of the always loaded part, and of each cell.
fn in_parts(built: &BuiltWorld) -> (Vec<&str>, Vec<Vec<&str>>) {
    let always = built.always_loaded.entities.iter();
    let cells = built.cells.iter().map(|cell| {
        let entities = cell.entities.iter();
        entities.map(|entity| entity.name.as_str()).collect()
    });
    (
        always.map(|entity| entity.name.as_str()).collect(),
        cells.collect(),
    )
}

const MARKED: WhyAlwaysLoaded = WhyAlwaysLoaded::Marked;
const REACHES: WhyAlwaysLoaded = WhyAlwaysLoaded::ReachesEverywhere;
const UNDER: WhyAlwaysLoaded = WhyAlwaysLoaded::UnderAlwaysLoaded;
const SETTING: WhyAlwaysLoaded = WhyAlwaysLoaded::HasSetting;
const OVER: WhyAlwaysLoaded = WhyAlwaysLoaded::OverAlwaysLoaded;
const OVER_LAYER: WhyAlwaysLoaded = WhyAlwaysLoaded::OverLayer;
