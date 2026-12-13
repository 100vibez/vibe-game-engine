//! The parts of a built world are spawned one by one into a world, and removed
//! (REQ-SCENE-037). The grid of the tests has cells of 10, 20 and 40 units.

use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::{Children, ChildrenIds, Name, Parent, Transform};
use vibe_scene::{
    BuiltWorld, ComponentData, ComponentRegistry, EntityData, EntityIdMap, EntityRef, GridSettings,
    InScene, ModelBoxes, RuntimeScene, SceneDocument, SceneError, SceneHandle, SceneSources,
    SceneSpawner, SpawnProblem,
};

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

fn registry() -> ComponentRegistry {
    let mut registry = ComponentRegistry::with_builtins();
    registry.register::<Lock>("Lock");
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

fn lock(entity: EntityData, key: u128) -> EntityData {
    with(entity, "Lock", json!({ "key": id(key) }))
}

/// A street that is too long for the grid, with two things under it: a house with a door
/// in one cell, and a gate in another. The door is locked by the street, and the gate by
/// the house.
fn street() -> BuiltWorld {
    let long = Transform::IDENTITY.with_scale(Vec3::new(100.0, 1.0, 1.0));
    let mut street = EntityData::with_id(id(1), "Street");
    street.transform = long;
    let street = with(street, "Mesh", json!({ "source": { "Primitive": "Cube" } }));
    let mut scene = SceneDocument::new("Street");
    scene.entities = vec![
        street,
        point(2, "House", 0.05, 5.0).with_parent(id(1)),
        lock(point(3, "Door", 0.0, 1.0), 1).with_parent(id(2)),
        lock(point(4, "Gate", 0.25, 5.0), 2).with_parent(id(1)),
    ];
    let sources = SceneSources::new(|_| Err(SceneError::Io(std::io::ErrorKind::NotFound.into())));
    let models = ModelBoxes::new(|file| Err(format!("{file} is not there")));
    let built = BuiltWorld::build(&scene, &sources, &registry(), &models, GRID);
    let built = built.expect("the world is built");
    assert_eq!(built.warnings, []);
    built
}

/// The parts of the street: the always loaded part, the cell of the house and that of the
/// gate.
fn parts() -> (RuntimeScene, RuntimeScene, RuntimeScene) {
    let built = street();
    let names = |part: &RuntimeScene| -> Vec<String> {
        let entities = part.entities.iter();
        entities.map(|entity| entity.name.clone()).collect()
    };
    assert_eq!(names(&built.always_loaded), ["Street"]);
    let [house, gate] = &built.cells[..] else {
        panic!("the street has {} cells", built.cells.len());
    };
    assert_eq!(
        (names(house), names(gate)),
        (
            vec!["House".to_owned(), "Door".to_owned()],
            vec!["Gate".to_owned()]
        )
    );
    (built.always_loaded.clone(), house.clone(), gate.clone())
}

fn new_world() -> World {
    let mut world = World::new();
    world.insert_resource(registry());
    world
}

fn entity_of(world: &World, number: u128) -> Entity {
    let ids = world.get_resource::<EntityIdMap>().expect("the map of ids");
    ids.get_entity(id(number)).expect("the entity is spawned")
}

fn ids_under(world: &World, parent: Entity) -> Vec<u128> {
    let ids = world.get::<ChildrenIds>(parent).expect("the list");
    ids.0.iter().map(|id| id.as_u128()).collect()
}

fn part(world: &mut World, part: &RuntimeScene) -> SceneHandle {
    let spawned = SceneSpawner::spawn_runtime_part_reporting(world, part);
    let (handle, warnings) = spawned.expect("the part spawns");
    assert_eq!(warnings, []);
    handle
}

/// Criterion 8: a cell is one spawn, with a handle of its own. Its entities are in the map
/// of ids, and those without a parent in the cell are under the entity of the always
/// loaded part. A component of the cell names an entity of that part.
#[test]
fn req_scene_037_a_cell_is_spawned_under_the_always_loaded_part() {
    let (always, house_cell, _) = parts();
    let mut world = new_world();
    let above = part(&mut world, &always);

    let cell = part(&mut world, &house_cell);

    assert_ne!(cell, above);
    let [street, house, door] = [1, 2, 3].map(|number| entity_of(&world, number));
    let of_cell = SceneSpawner::entities(&world, cell).expect("the spawn");
    assert_eq!(of_cell, [house, door]);
    assert_eq!(world.get::<InScene>(house), Some(&InScene(cell)));
    assert_eq!(world.get::<InScene>(street), Some(&InScene(above)));
    let parent = |entity| world.get::<Parent>(entity).map(|parent| parent.get());
    assert_eq!((parent(house), parent(door)), (Some(street), Some(house)));
    assert_eq!(ids_under(&world, street), [2]);
    let lock = world.get::<Lock>(door).expect("the door has its lock");
    assert_eq!((lock.key.entity(), lock.key.id()), (street, id(1)));
}

/// Criterion 8: removing the spawn of a cell leaves the part above it, which no longer has
/// the entities of the cell in its lists of children. The cell is spawned again as it
/// was.
#[test]
fn req_scene_037_a_removed_cell_leaves_the_part_above_it() {
    let (always, house_cell, gate_cell) = parts();
    let mut world = new_world();
    part(&mut world, &always);
    let cell = part(&mut world, &house_cell);
    let gate = part(&mut world, &gate_cell);
    let street = entity_of(&world, 1);
    assert_eq!(ids_under(&world, street), [2, 4]);
    // The game removes the house itself, with the door under it.
    world.despawn(entity_of(&world, 2));

    SceneSpawner::despawn(&mut world, cell).expect("the cell is removed");

    assert_eq!(ids_under(&world, street), [4]);
    let under: Vec<Entity> = world
        .get::<Children>(street)
        .expect("children")
        .iter()
        .copied()
        .collect();
    assert_eq!(under, [entity_of(&world, 4)]);
    assert_eq!(world.get_resource::<EntityIdMap>().expect("ids").len(), 2);
    assert!(SceneSpawner::entities(&world, gate).is_ok());

    part(&mut world, &house_cell);
    // The house is the last child now: the order is that of the spawns.
    assert_eq!(ids_under(&world, street), [4, 2]);
    assert_eq!(world.get_resource::<EntityIdMap>().expect("ids").len(), 4);
}

/// A part whose parent is not in the world, or was removed from it, is not spawned: the
/// error names the entity and the parent, and the world is as it was.
#[test]
fn req_scene_037_a_cell_without_its_parent_in_the_world_is_refused() {
    let (always, house_cell, _) = parts();
    let mut world = new_world();
    let refused = |world: &mut World| {
        let before = world.entity_count();
        let spawned = SceneSpawner::spawn_runtime_part_reporting(world, &house_cell);
        let Err(SceneError::ParentNotInWorld {
            entity,
            name,
            parent,
        }) = spawned
        else {
            panic!("the cell was spawned: {spawned:?}");
        };
        assert_eq!((entity, name.as_str(), parent), (id(2), "House", id(1)));
        assert_eq!(world.entity_count(), before);
    };

    // The always loaded part was never spawned.
    refused(&mut world);

    // It was spawned, and the game removed its entity.
    part(&mut world, &always);
    world.despawn(entity_of(&world, 1));
    refused(&mut world);
    let ids = world.get_resource::<EntityIdMap>().expect("the map of ids");
    assert_eq!(ids.get_entity(id(2)), None);
}

/// The spawner of a whole scene still refuses a parent that is not in the scene, also
/// when the world has an entity with that id.
#[test]
fn req_scene_037_a_whole_scene_does_not_take_a_parent_from_the_world() {
    let (always, house_cell, _) = parts();
    let mut world = new_world();
    part(&mut world, &always);

    let spawned = SceneSpawner::spawn_runtime_reporting(&mut world, &house_cell);

    assert!(
        matches!(spawned, Err(SceneError::DanglingParent { .. })),
        "{spawned:?}"
    );
}

/// A component of a whole scene names an entity of that scene only (REQ-SCENE-022), also
/// when the world has an entity with the id that it names.
#[test]
fn req_scene_037_a_whole_scene_names_no_entity_of_another_spawn() {
    let (always, ..) = parts();
    let mut world = new_world();
    part(&mut world, &always);
    let mut yard = SceneDocument::new("Yard");
    yard.entities = vec![lock(point(9, "Chest", 0.0, 0.0), 1)];

    let spawned = SceneSpawner::spawn_reporting(&mut world, &yard);
    let (_, warnings) = spawned.expect("the yard is spawned");

    let [warning] = &warnings[..] else {
        panic!("{warnings:?}");
    };
    assert_eq!(warning.entity, "Chest");
    assert!(world.get::<Lock>(entity_of(&world, 9)).is_none());
}

/// A component that names an entity of a cell that is not loaded is left out, with a
/// warning, and the rest of the cell is spawned. With that cell loaded, it is read.
#[test]
fn req_scene_037_a_component_names_an_entity_of_a_loaded_part_only() {
    let (always, house_cell, gate_cell) = parts();
    let mut world = new_world();
    part(&mut world, &always);

    let spawned = SceneSpawner::spawn_runtime_part_reporting(&mut world, &gate_cell);
    let (alone, warnings) = spawned.expect("the gate is spawned");

    let [warning] = &warnings[..] else {
        panic!("{warnings:?}");
    };
    assert_eq!(
        (warning.entity.as_str(), warning.component.as_str()),
        ("Gate", "Lock")
    );
    assert!(
        matches!(warning.problem, SpawnProblem::InvalidData(_)),
        "{warning:?}"
    );
    let gate = entity_of(&world, 4);
    assert_eq!(
        world.get::<Name>(gate).map(|name| name.0.as_str()),
        Some("Gate")
    );
    assert!(world.get::<Lock>(gate).is_none());

    SceneSpawner::despawn(&mut world, alone).expect("the gate is removed");
    part(&mut world, &house_cell);
    part(&mut world, &gate_cell);
    let lock = world.get::<Lock>(entity_of(&world, 4)).expect("the lock");
    assert_eq!(lock.key.entity(), entity_of(&world, 2));
}
