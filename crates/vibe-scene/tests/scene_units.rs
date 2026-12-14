//! A runtime scene that is not a world is put into a world unit by unit (REQ-SCENE-044):
//! the build step says which of its entities are put together, and the units give the
//! world of the scene spawned whole.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::{ChildrenIds, Name, Parent, Transform};
use vibe_scene::{
    derived_id, BuiltScene, ComponentData, ComponentRegistry, EntityData, EntityIdMap, EntityRef,
    RuntimeEntity, RuntimeScene, SceneDocument, SceneError, SceneHandle, SceneSources,
    SceneSpawner, SpawnProblem,
};

const TREE: &str = "props/tree.vscene";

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

fn point(number: u128, name: &str) -> EntityData {
    let mut entity = EntityData::with_id(id(number), name);
    entity.transform = Transform::from_xyz(number as f32, 0.0, 0.0);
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

/// A tree with a trunk and a nest under it.
fn sources() -> SceneSources {
    SceneSources::new(|path| {
        if path != TREE {
            return Err(SceneError::Io(std::io::ErrorKind::NotFound.into()));
        }
        let mut tree = SceneDocument::new("Tree");
        tree.entities = vec![point(11, "Trunk"), point(12, "Nest").with_parent(id(11))];
        Ok(tree)
    })
}

fn built_with_warnings(entities: Vec<EntityData>) -> BuiltScene {
    let mut scene = SceneDocument::new("Camp");
    scene.entities = entities;
    let built = RuntimeScene::build(&scene, &sources(), &registry());
    built.expect("the scene is built")
}

fn built(entities: Vec<EntityData>) -> RuntimeScene {
    let built = built_with_warnings(entities);
    assert_eq!(built.warnings, []);
    built.scene
}

/// The nest of the tree that is the instance with this id.
fn nest_of(instance: u128) -> Uuid {
    derived_id(id(instance), &[id(12)])
}

/// A camp: a fire; a tent with a bed, and a pillow that is written before the bed; a chest
/// whose lock names a key that is written at the end; an oak, which is an instance; a
/// flag whose lock names the nest of the oak, and whose ring names the flag itself and
/// the fire twice; the key, whose lock names the fire; and a stone.
fn camp() -> RuntimeScene {
    let flag = with(
        ring(point(7, "Flag"), &[7, 1, 1]),
        "Lock",
        json!({ "key": nest_of(6) }),
    );
    built(vec![
        point(1, "Fire"),
        point(2, "Tent"),
        point(4, "Pillow").with_parent(id(3)),
        point(3, "Bed").with_parent(id(2)),
        lock(point(5, "Chest"), id(8)),
        point(6, "Oak").with_instance(TREE),
        flag,
        lock(point(8, "Key"), id(1)),
        point(9, "Stone"),
    ])
}

fn names_in(unit: &[RuntimeEntity]) -> Vec<&str> {
    unit.iter().map(|entity| entity.name.as_str()).collect()
}

fn names_of(units: &[Vec<RuntimeEntity>]) -> Vec<Vec<&str>> {
    units.iter().map(|unit| names_in(unit)).collect()
}

/// The build step gives every runtime scene each entity with each entity of the scene
/// that a component of it names, in the order of the entities: once for an entity that is
/// named twice, and not an entity with itself. An entity of an instance is named by its
/// derived id. The bytes keep the pairs, and `into_units` makes one unit of the entities
/// that they join.
#[test]
fn req_scene_044_a_runtime_scene_says_which_entities_are_put_together() {
    let camp = camp();
    let pairs = [
        (id(5), id(8)),
        (id(7), nest_of(6)),
        (id(7), id(1)),
        (id(8), id(1)),
    ];
    assert_eq!(camp.together, pairs);

    let bytes = camp.to_bytes().expect("the bytes");
    let read = RuntimeScene::from_bytes(&bytes).expect("the scene is read");
    assert_eq!(read, camp);
    // Bytes of the form before this one are refused: their scene does not say it.
    let mut older = bytes.clone();
    older[4..8].copy_from_slice(&4_u32.to_le_bytes());
    let refused = RuntimeScene::from_bytes(&older);
    assert!(
        matches!(refused, Err(SceneError::RuntimeScene(_))),
        "{refused:?}"
    );
    let units = read.into_units().expect("the units");

    assert_eq!(
        names_of(&units),
        [
            vec!["Fire", "Chest", "Oak", "Trunk", "Nest", "Flag", "Key"],
            vec!["Tent", "Pillow", "Bed"],
            vec!["Stone"]
        ]
    );
    // A scene without a reference has a unit for each entity without a parent.
    let plain = built(vec![point(1, "Fire"), point(2, "Tent"), point(3, "Bed")]);
    assert_eq!(plain.together, []);
    let units = plain.into_units().expect("the units");
    assert_eq!(names_of(&units), [["Fire"], ["Tent"], ["Bed"]]);
}

fn new_world() -> World {
    let mut world = World::new();
    world.insert_resource(registry());
    world
}

fn entity_of(world: &World, id: Uuid) -> Entity {
    let ids = world.get_resource::<EntityIdMap>().expect("the map of ids");
    ids.get_entity(id).expect("the entity is spawned")
}

/// What a world has of each entity of a spawn, in the order of the ids: the name, the
/// place, the parent, the children in their order, and the ids that its lock and its
/// ring name.
type Seen = Vec<(Uuid, String, f32, Option<Uuid>, Vec<Uuid>, Vec<Uuid>)>;

fn seen(world: &World, spawn: SceneHandle) -> Seen {
    let id_of = |entity: Entity| {
        let ids = world.get_resource::<EntityIdMap>().expect("the map of ids");
        ids.get_id(entity).expect("the entity has an id")
    };
    let entities = SceneSpawner::entities(world, spawn).expect("the spawn");
    let mut seen: Seen = Vec::new();
    for entity in entities {
        let name = world.get::<Name>(entity).expect("a name").0.clone();
        let x = world.get::<Transform>(entity).expect("a place").position.x;
        let parent = world
            .get::<Parent>(entity)
            .map(|parent| id_of(parent.get()));
        let children = world.get::<ChildrenIds>(entity).map(|ids| ids.0.clone());
        let lock = world.get::<Lock>(entity).map(|lock| lock.key.entity());
        let ring = world.get::<Ring>(entity).map(|ring| ring.keys.clone());
        let ring = ring.into_iter().flatten().map(|key| key.entity());
        let named = lock.into_iter().chain(ring).map(id_of).collect();
        seen.push((
            id_of(entity),
            name,
            x,
            parent,
            children.unwrap_or_default(),
            named,
        ));
    }
    seen.sort_by_key(|entity| entity.0);
    seen
}

/// A scene that is put into a world unit by unit is one spawn, and the world is the one
/// of the scene spawned whole: the same entities, places, parents, order of children and
/// entities that the components name. No unit gives a warning: every entity that a
/// component of a unit names is in the unit.
#[test]
fn req_scene_044_a_scene_put_unit_by_unit_is_the_scene_spawned_whole() {
    let mut whole = new_world();
    let spawned = SceneSpawner::spawn_runtime_reporting(&mut whole, &camp());
    let (of_whole, warnings) = spawned.expect("the scene spawns");
    assert_eq!(warnings, []);

    let mut in_units = new_world();
    let mut spawn = None;
    for unit in camp().into_units().expect("the units") {
        let put = SceneSpawner::spawn_runtime_unit_reporting(&mut in_units, spawn, &unit);
        let (handle, warnings) = put.expect("the unit spawns");
        assert_eq!(warnings, [], "{:?}", names_in(&unit));
        assert_eq!(spawn.unwrap_or(handle), handle, "one spawn");
        spawn = Some(handle);
        // What a lock of the world names is in the world.
        let mut locks = in_units.query::<&Lock>();
        let named: Vec<Entity> = locks
            .iter(&in_units)
            .map(|lock| lock.key.entity())
            .collect();
        assert!(named.iter().all(|entity| in_units.contains(*entity)));
    }
    let of_units = spawn.expect("the scene has units");

    assert_eq!(seen(&in_units, of_units).len(), 11);
    assert_eq!(seen(&in_units, of_units), seen(&whole, of_whole));
    let bed = entity_of(&in_units, id(3));
    assert_eq!(
        in_units.get::<ChildrenIds>(bed).expect("the list").0,
        [id(4)]
    );
    let chest = in_units.get::<Lock>(entity_of(&in_units, id(5)));
    let key = entity_of(&in_units, id(8));
    assert_eq!(chest.expect("the lock").key.entity(), key);
    let flag = in_units.get::<Ring>(entity_of(&in_units, id(7)));
    assert_eq!(flag.expect("the ring").keys.len(), 3);
}

/// A unit of a scene names no entity of another spawn, as a scene that is spawned whole
/// does not: the build step leaves a component out that names an entity that the scene
/// does not have, with a warning, and gives no pair for it.
#[test]
fn req_scene_044_a_component_that_names_no_entity_of_the_scene_is_not_built() {
    let built = built_with_warnings(vec![
        lock(point(5, "Chest"), id(99)),
        ring(point(7, "Flag"), &[5, 99]),
    ]);

    let warned = built.warnings.iter();
    let warned: Vec<(&str, &str)> = warned
        .map(|warning| (warning.entity.as_str(), warning.component.as_str()))
        .collect();
    assert_eq!(warned, [("Chest", "Lock"), ("Flag", "Ring")]);
    let invalid = |problem: &SpawnProblem| matches!(problem, SpawnProblem::InvalidData(_));
    assert!(built
        .warnings
        .iter()
        .all(|warning| invalid(&warning.problem)));
    for entity in &built.scene.entities {
        let names: Vec<&str> = entity
            .components
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(names, [] as [&str; 0], "{}", entity.name);
    }
    // The ring names the chest too. The pair is there, and joins two units for nothing.
    assert_eq!(built.scene.together, [(id(7), id(5))]);
    let units = built.scene.into_units().expect("the units");
    assert_eq!(names_of(&units), [["Chest", "Flag"]]);
}
