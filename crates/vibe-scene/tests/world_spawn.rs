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
    InScene, ModelBoxes, RuntimeEntity, RuntimeScene, SceneDocument, SceneError, SceneHandle,
    SceneSources, SceneSpawner, SpawnProblem,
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

/// A street with two things under it: a house with a door, and a gate. The door is locked
/// by the street, and the gate by the house.
fn street() -> RuntimeScene {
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
    let built = RuntimeScene::build(&scene, &sources, &registry());
    let built = built.expect("the scene is built");
    assert_eq!(built.warnings, []);
    built.scene
}

/// The street in three parts: the street as the always loaded part, the house with its
/// door as one cell, and the gate as another.
///
/// The parts are made by hand. The build step puts the gate with the house, because its
/// lock names the house (REQ-SCENE-040). These parts are for what the spawner does with a
/// part that names an entity of another part.
fn parts() -> (RuntimeScene, RuntimeScene, RuntimeScene) {
    let street = street();
    let part = |names: &[&str]| {
        let entities = street.entities.iter();
        let of_part = entities.filter(|entity| names.contains(&entity.name.as_str()));
        RuntimeScene {
            entities: of_part.cloned().collect(),
            ..street.clone()
        }
    };
    (part(&["Street"]), part(&["House", "Door"]), part(&["Gate"]))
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
    let spawned = SceneSpawner::spawn_runtime_unit_reporting(world, None, &part.entities);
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
        let spawned = SceneSpawner::spawn_runtime_unit_reporting(world, None, &house_cell.entities);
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

    let spawned = SceneSpawner::spawn_runtime_unit_reporting(&mut world, None, &gate_cell.entities);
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

/// A square with five things in one cell: a well, a stall with a box that has a coin in
/// it, a lamp, and a bench. The box is written before the stall. The bench is locked by
/// the lamp, so the build step makes one unit of the two (REQ-SCENE-040).
fn square() -> RuntimeScene {
    let mut scene = SceneDocument::new("Square");
    scene.entities = vec![
        point(1, "Well", 1.0, 1.0),
        point(3, "Box", 0.0, 0.0).with_parent(id(2)),
        point(2, "Stall", 2.0, 2.0),
        point(5, "Lamp", 3.0, 3.0),
        point(4, "Coin", 0.0, 0.0).with_parent(id(3)),
        lock(point(6, "Bench", 4.0, 4.0), 5),
    ];
    let sources = SceneSources::new(|_| Err(SceneError::Io(std::io::ErrorKind::NotFound.into())));
    let models = ModelBoxes::new(|file| Err(format!("{file} is not there")));
    let built = BuiltWorld::build(&scene, &sources, &registry(), &models, GRID);
    let built = built.expect("the world is built");
    let [cell] = &built.cells[..] else {
        panic!("the square has {} cells", built.cells.len());
    };
    assert_eq!(built.parts.units.len(), 3);
    cell.clone()
}

/// The square as a part that says nothing of references: the lamp and the bench are two
/// units. The always loaded part of a world has such units, and so the spawner can be
/// given a component that names an entity that is not in the world yet.
fn square_by_parents() -> RuntimeScene {
    RuntimeScene {
        together: Vec::new(),
        ..square()
    }
}

fn names_in(unit: &[RuntimeEntity]) -> Vec<&str> {
    unit.iter().map(|entity| entity.name.as_str()).collect()
}

fn names_of(units: &[Vec<RuntimeEntity>]) -> Vec<Vec<&str>> {
    units.iter().map(|unit| names_in(unit)).collect()
}

/// Criterion 5: a cell is divided into the units of the build step, each an entity with
/// everything under it. Every entity is in one unit, also one that is written before its
/// parent.
#[test]
fn req_scene_039_a_cell_is_divided_into_its_units() {
    let cell = square_by_parents();
    let written = ["Well", "Box", "Stall", "Lamp", "Coin", "Bench"];
    assert_eq!(names_in(&cell.entities), written);

    let units = cell.into_units().expect("the cell has units");

    assert_eq!(
        names_of(&units),
        [
            vec!["Well"],
            vec!["Box", "Stall", "Coin"],
            vec!["Lamp"],
            vec!["Bench"]
        ]
    );

    // A part of a world can have a parent in another part: the entity is a unit.
    let (always, house_cell, gate_cell) = parts();
    let of = |part: RuntimeScene| part.into_units().expect("the part has units");
    assert_eq!(names_of(&of(always)), [["Street"]]);
    assert_eq!(names_of(&of(house_cell)), [["House", "Door"]]);
    assert_eq!(names_of(&of(gate_cell)), [["Gate"]]);
    let empty = RuntimeScene {
        entities: Vec::new(),
        ..square_by_parents()
    };
    assert_eq!(of(empty).len(), 0);
}

/// A part that the build step did not make is refused, and not divided: an id that is
/// used twice, and an entity that is its own ancestor.
#[test]
fn req_scene_039_a_part_with_a_ring_of_parents_has_no_units() {
    let mut twice = square();
    twice.entities[3].id = id(1);
    assert!(
        matches!(twice.into_units(), Err(SceneError::DuplicateEntity { .. })),
        "an id that is used twice"
    );

    let mut ring = square();
    // The stall goes under the coin, which is under the box, which is under the stall.
    ring.entities[2].parent = Some(id(4));
    assert!(
        matches!(ring.into_units(), Err(SceneError::ParentCycle { .. })),
        "an entity that is its own ancestor"
    );
}

/// Criteria 5 and 6: the units of a cell are put into a world one by one, into one spawn.
/// Each appears whole, with its entities under each other. The spawn has the entities of
/// every unit that was put, and removing it takes them all.
#[test]
fn req_scene_039_the_units_of_a_cell_become_one_spawn() {
    let units = square_by_parents()
        .into_units()
        .expect("the cell has units");
    let mut world = new_world();
    let put = |world: &mut World, into, unit: usize| {
        let spawned = SceneSpawner::spawn_runtime_unit_reporting(world, into, &units[unit]);
        spawned.expect("the unit is spawned")
    };
    let count = |world: &mut World| world.query::<&Name>().iter(world).count();

    let (spawn, warnings) = put(&mut world, None, 0);
    assert_eq!((warnings, count(&mut world)), (vec![], 1));
    let (same, warnings) = put(&mut world, Some(spawn), 1);
    assert_eq!((same, warnings, count(&mut world)), (spawn, vec![], 4));
    let stall = entity_of(&world, 2);
    let the_box = entity_of(&world, 3);
    assert_eq!(ids_under(&world, stall), [3]);
    assert_eq!(ids_under(&world, the_box), [4]);
    assert_eq!(
        world.get::<Parent>(entity_of(&world, 4)).map(Parent::get),
        Some(the_box)
    );
    for number in 1..=4 {
        let of = world.get::<InScene>(entity_of(&world, number));
        assert_eq!(of.map(|of| of.0), Some(spawn), "entity {number}");
    }

    put(&mut world, Some(spawn), 2);
    let (_, warnings) = put(&mut world, Some(spawn), 3);
    // The bench names the lamp, a unit that was put before it.
    assert_eq!(warnings, []);
    let bench = world.get::<Lock>(entity_of(&world, 6)).expect("the lock");
    assert_eq!(bench.key.entity(), entity_of(&world, 5));
    let entities = SceneSpawner::entities(&world, spawn).expect("the spawn");
    assert_eq!(entities.len(), 6);
    assert_eq!(count(&mut world), 6);

    SceneSpawner::despawn(&mut world, spawn).expect("the spawn is removed");
    assert_eq!(count(&mut world), 0);
    let ids = world.get_resource::<EntityIdMap>().expect("the map of ids");
    assert!((1..=6).all(|number| ids.get_entity(id(number)).is_none()));
}

/// A unit is not added to a spawn that was removed, and a unit that is refused leaves the
/// spawn as it was.
#[test]
fn req_scene_039_a_unit_is_not_added_to_a_spawn_that_is_gone() {
    let units = square_by_parents()
        .into_units()
        .expect("the cell has units");
    let mut world = new_world();
    let put = |world: &mut World, into, unit: usize| {
        SceneSpawner::spawn_runtime_unit_reporting(world, into, &units[unit])
    };
    let count = |world: &mut World| world.query::<&Name>().iter(world).count();
    let (spawn, _) = put(&mut world, None, 0).expect("the well");

    // The well is there already: its id cannot be used again.
    let again = put(&mut world, Some(spawn), 0);
    assert!(
        matches!(again, Err(SceneError::IdInWorld { .. })),
        "{again:?}"
    );
    assert_eq!(count(&mut world), 1);
    let entities = SceneSpawner::entities(&world, spawn).expect("the spawn");
    assert_eq!(entities.len(), 1);

    SceneSpawner::despawn(&mut world, spawn).expect("the spawn is removed");
    let into_nothing = put(&mut world, Some(spawn), 1);
    assert!(
        matches!(into_nothing, Err(SceneError::NotSpawned(_))),
        "{into_nothing:?}"
    );
    assert_eq!(count(&mut world), 0);
}

/// A component that names an entity of a unit that is put later is left out, with a
/// warning, and is read again when that unit is there. An entity that is gone by then is
/// passed over, and a component that still cannot be read gives its warning again.
#[test]
fn req_scene_039_a_component_is_read_again_when_the_entity_that_it_names_is_there() {
    let units = square_by_parents()
        .into_units()
        .expect("the cell has units");
    let [_, _, lamp, bench] = &units[..] else {
        panic!("the square has {} units", units.len());
    };
    let mut world = new_world();
    let put = |world: &mut World, into, unit: &[RuntimeEntity]| {
        let spawned = SceneSpawner::spawn_runtime_unit_reporting(world, into, unit);
        spawned.expect("the unit is spawned")
    };

    // The bench names the lamp, and is put before it.
    let (spawn, warnings) = put(&mut world, None, bench);
    let [warning] = &warnings[..] else {
        panic!("{warnings:?}");
    };
    assert_eq!(
        (warning.entity_id, warning.component.as_str()),
        (id(6), "Lock")
    );
    assert!(world.get::<Lock>(entity_of(&world, 6)).is_none());

    let still = SceneSpawner::spawn_runtime_components_reporting(&mut world, bench);
    assert_eq!(still, warnings, "the lamp is not there yet");
    assert!(world.get::<Lock>(entity_of(&world, 6)).is_none());

    put(&mut world, Some(spawn), lamp);
    let none = SceneSpawner::spawn_runtime_components_reporting(&mut world, bench);
    assert_eq!(none, []);
    let lock = world.get::<Lock>(entity_of(&world, 6)).expect("the lock");
    assert_eq!(lock.key.entity(), entity_of(&world, 5));
    let count = world.query::<&Name>().iter(&world).count();
    assert_eq!(count, 2, "no entity was made");

    let the_bench = entity_of(&world, 6);
    world.despawn(the_bench);
    let none = SceneSpawner::spawn_runtime_components_reporting(&mut world, bench);
    assert_eq!(none, []);
    assert!(!world.contains(the_bench));
}
