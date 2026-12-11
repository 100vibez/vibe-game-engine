//! A scene spawned from code as an instance: REQ-SCENE-024 (`from_code`).
//! A component that names an entity: REQ-SCENE-022 (`references`).
//! A scene inside a scene: REQ-SCENE-018 (`placing`), REQ-SCENE-019 (`ids`) and
//! REQ-SCENE-021 (`in_itself`), and the changes of an instance, REQ-SCENE-020 (`changes`). The sources are given from memory, except in the test of
//! the default, which reads files of a temporary folder.

mod changes;
mod from_code;
mod ids;
mod in_itself;
mod placing;
mod references;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vibe_core::ecs::{component, Entity, World};
use vibe_core::{EntityId, Name, Parent, Transform};
use vibe_scene::{
    ComponentRegistry, EntityData, EntityIdMap, SceneDocument, SceneError, SceneSources,
    SceneSpawner,
};

/// A component that the tests register under the name `Health`.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Health {
    points: u32,
}
component!(Health);

/// An id that is easy to read in a failure.
fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

/// An entity with a fixed id.
fn entity(number: u128, name: &str) -> EntityData {
    EntityData::with_id(id(number), name)
}

/// A scene with the given entities.
fn scene(name: &str, entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new(name);
    scene.entities = entities;
    scene
}

/// The scene `tree.scene.json`: a trunk (11) with health, and a crown (12) under it.
fn tree() -> SceneDocument {
    let mut tree = scene(
        "Tree",
        vec![entity(11, "Trunk"), entity(12, "Crown").with_parent(id(11))],
    );
    tree.set_component(id(11), "Health", &Health { points: 3 })
        .expect("the trunk is in the scene");
    tree
}

const TREE: &str = "tree.scene.json";

/// Sources from memory. A path that is not listed is a file that is not found.
fn sources<P: AsRef<str>>(scenes: Vec<(P, SceneDocument)>) -> SceneSources {
    let scenes: HashMap<String, SceneDocument> = scenes
        .into_iter()
        .map(|(path, scene)| (path.as_ref().to_owned(), scene))
        .collect();
    SceneSources::new(move |path| {
        let found = scenes.get(path).cloned();
        found.ok_or_else(|| SceneError::Io(std::io::ErrorKind::NotFound.into()))
    })
}

/// A world with these sources and with the component `Health`.
fn world<P: AsRef<str>>(scenes: Vec<(P, SceneDocument)>) -> World {
    let mut world = World::new();
    let mut registry = ComponentRegistry::with_builtins();
    registry.register::<Health>("Health");
    world.insert_resource(registry);
    world.insert_resource(sources(scenes));
    world
}

/// For a world without sources of its own.
fn no_scenes() -> Vec<(&'static str, SceneDocument)> {
    Vec::new()
}

fn entity_of(world: &World, id: Uuid) -> Entity {
    let found = world.resource::<EntityIdMap>().get_entity(id);
    found.unwrap_or_else(|| panic!("{id} is not in the map"))
}

/// One spawned entity, as the tests compare it.
#[derive(Debug, PartialEq)]
struct Seen {
    id: Uuid,
    name: String,
    parent: Option<Uuid>,
    position: [f32; 3],
    health: Option<u32>,
}

/// Every entity of the world, sorted by id.
fn seen(world: &mut World) -> Vec<Seen> {
    let mut query = world.query::<(Entity, &EntityId, &Name, &Transform)>();
    let found: Vec<(Entity, Uuid, String, Transform)> = query
        .iter(world)
        .map(|(entity, id, name, transform)| (entity, id.0, name.as_str().to_owned(), *transform))
        .collect();
    let mut seen: Vec<Seen> = found
        .into_iter()
        .map(|(entity, id, name, transform)| Seen {
            id,
            name,
            parent: world
                .get::<Parent>(entity)
                .and_then(|parent| world.get::<EntityId>(parent.0))
                .map(|id| id.0),
            position: transform.position.to_array(),
            health: world.get::<Health>(entity).map(|health| health.points),
        })
        .collect();
    seen.sort_by_key(|seen| seen.id);
    seen
}

/// The names of the entities, each with the name of its parent, sorted.
fn names(world: &mut World) -> Vec<(String, Option<String>)> {
    let seen = seen(world);
    let name_of = |id: Uuid| {
        seen.iter()
            .find(|seen| seen.id == id)
            .map(|seen| seen.name.clone())
    };
    let mut names: Vec<(String, Option<String>)> = seen
        .iter()
        .map(|seen| (seen.name.clone(), seen.parent.and_then(name_of)))
        .collect();
    names.sort();
    names
}

fn count(world: &mut World) -> usize {
    world.query::<&EntityId>().iter(world).count()
}
