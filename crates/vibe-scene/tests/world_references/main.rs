//! Entities of a world that refer to each other are loaded together (REQ-SCENE-040): how
//! the build step joins units (`joining`), what it does with a reference into a layer or
//! out of it (`layers`), and what a game gets of it (`loaded`). The grid of the tests has
//! cells of 10, 20 and 40 units.

mod joining;
mod layers;
mod loaded;

use std::collections::HashSet;

use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_core::ecs::World;
use vibe_core::Transform;
use vibe_scene::{
    derived_id, BuiltWorld, Cell, ComponentData, ComponentRegistry, EntityData, EntityIdMap,
    EntityRef, GridSettings, ModelBoxes, ReferenceEffect, RuntimeEntity, RuntimeScene,
    SceneDocument, SceneError, SceneSources, SceneSpawner, SpawnProblem, UnitReference,
    WhyAlwaysLoaded, WorldParts,
};

const TREE: &str = "props/tree.vscene";
const TRUNK: u128 = 11;
const NEST: u128 = 12;

const GRID: GridSettings = GridSettings {
    cell_side: 10.0,
    levels: 3,
};

/// A lock that a key opens.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Lock {
    key: EntityRef,
}
vibe_core::component!(Lock);

/// A ring with keys on it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Ring {
    keys: Vec<EntityRef>,
}
vibe_core::component!(Ring);

fn registry() -> ComponentRegistry {
    let mut registry = ComponentRegistry::with_builtins();
    registry.register::<Lock>("Lock");
    registry.register::<Ring>("Ring");
    registry
}

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

fn point(number: u128, name: &str, x: f32, z: f32) -> EntityData {
    let mut entity = EntityData::with_id(id(number), name);
    entity.transform = Transform::from_xyz(x, 0.0, z);
    entity
}

fn with(entity: EntityData, name: &str, data: Value) -> EntityData {
    entity.with_component(name, ComponentData::from(data))
}

fn lock(entity: EntityData, key: Uuid) -> EntityData {
    with(entity, "Lock", json!({ "key": key }))
}

fn ring(entity: EntityData, keys: &[u128]) -> EntityData {
    let keys: Vec<Uuid> = keys.iter().map(|key| id(*key)).collect();
    with(entity, "Ring", json!({ "keys": keys }))
}

/// A street along x that is too long for the grid, so it is always loaded.
fn street(number: u128) -> EntityData {
    let long = Transform::IDENTITY.with_scale(Vec3::new(100.0, 1.0, 1.0));
    let mut street = EntityData::with_id(id(number), "Street");
    street.transform = long;
    with(street, "Mesh", json!({ "source": { "Primitive": "Cube" } }))
}

fn scene(entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new("World");
    scene.entities = entities;
    scene
}

/// A tree: a trunk with a nest under it.
fn sources() -> SceneSources {
    SceneSources::new(|path| {
        if path != TREE {
            return Err(SceneError::Io(std::io::ErrorKind::NotFound.into()));
        }
        let mut tree = SceneDocument::new("Tree");
        tree.entities = vec![
            point(TRUNK, "Trunk", 0.0, 0.0),
            point(NEST, "Nest", 0.0, 0.0).with_parent(id(TRUNK)),
        ];
        Ok(tree)
    })
}

fn built(entities: Vec<EntityData>) -> BuiltWorld {
    let models = ModelBoxes::new(|file| Err(format!("{file} is not there")));
    let built = BuiltWorld::build(&scene(entities), &sources(), &registry(), &models, GRID);
    built.expect("the world is built")
}

fn parts(entities: Vec<EntityData>) -> WorldParts {
    built(entities).parts
}

fn cell(level: u32, x: i32, z: i32) -> Cell {
    Cell { level, x, z }
}

/// Each unit as the numbers of its entities, with its cell.
fn units(parts: &WorldParts) -> Vec<(Vec<u128>, Cell)> {
    let numbers = |ids: &[Uuid]| ids.iter().map(Uuid::as_u128).collect();
    let units = parts.units.iter();
    units
        .map(|unit| (numbers(&unit.entities), unit.cell))
        .collect()
}

/// The entities that are always loaded, as numbers, each with the reason.
fn always(parts: &WorldParts) -> Vec<(u128, WhyAlwaysLoaded)> {
    let entities = parts.always_loaded.iter();
    entities
        .map(|entity| (entity.entity.as_u128(), entity.why))
        .collect()
}

/// Each reference of the report: the entity, the component, the entity that is named and
/// what it did.
fn report(parts: &WorldParts) -> Vec<(&str, &str, &str, ReferenceEffect)> {
    let itself = |reference: &UnitReference| reference.entity_id == reference.named_id;
    assert!(
        !parts.references.iter().any(itself),
        "no entity names itself in the report"
    );
    let references = parts.references.iter();
    references
        .map(|it| {
            (
                it.entity.as_str(),
                it.component.as_str(),
                it.named.as_str(),
                it.effect,
            )
        })
        .collect()
}

fn names_in(unit: &[RuntimeEntity]) -> Vec<&str> {
    unit.iter().map(|entity| entity.name.as_str()).collect()
}

fn names_of(units: &[Vec<RuntimeEntity>]) -> Vec<Vec<&str>> {
    units.iter().map(|unit| names_in(unit)).collect()
}

const JOINED: ReferenceEffect = ReferenceEffect::JoinedUnits;
const MADE_ALWAYS_LOADED: ReferenceEffect = ReferenceEffect::MadeAlwaysLoaded;
