//! A component that names another entity of its scene (REQ-SCENE-022).

use super::*;
use serde_json::json;
use vibe_scene::{derived_id, ComponentData, EntityRef, OverrideData, SpawnProblem};

/// A component with a field that names an entity. Criterion 5: it is registered like any
/// other type.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Door {
    switch: EntityRef,
}
component!(Door);

/// The world of the other tests, with the component `Door` too.
fn world_with_door<P: AsRef<str>>(scenes: Vec<(P, SceneDocument)>) -> World {
    let mut world = world(scenes);
    world
        .get_resource_mut::<ComponentRegistry>()
        .expect("the helper gives a registry")
        .register::<Door>("Door");
    world
}

fn door(number: u128, switch: u128) -> EntityData {
    let data = ComponentData(json!({ "switch": id(switch) }));
    entity(number, "Door").with_component("Door", data)
}

/// The scene `room.scene.json`: a door (21) that names the switch (22), which is written
/// after it.
fn room() -> SceneDocument {
    scene("Room", vec![door(21, 22), entity(22, "Switch")])
}

const ROOM: &str = "room.scene.json";

/// The id of the entity that the door with this id names.
fn switch_of(world: &World, door: Uuid) -> Uuid {
    let door = world.get::<Door>(entity_of(world, door)).expect("a Door");
    let named = world.get::<EntityId>(door.switch.entity()).expect("an id");
    assert_eq!(door.switch.id(), named.0);
    named.0
}

/// Criteria 1 and 2: the field is written as an id and holds the entity after the spawn,
/// whether the named entity is written after or before.
#[test]
fn req_scene_022_a_component_holds_the_entity_that_it_names() {
    let mut world = world_with_door(no_scenes());
    let mut rooms = room();
    rooms.entities.push(door(23, 22));
    assert_eq!(
        rooms.entities[0].components["Door"].as_json(),
        &json!({ "switch": id(22) })
    );

    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &rooms).expect("spawns");

    assert_eq!(warnings, []);
    let door = world
        .get::<Door>(entity_of(&world, id(21)))
        .expect("a Door");
    assert_eq!(door.switch.entity(), entity_of(&world, id(22)));
    assert_eq!(switch_of(&world, id(23)), id(22));
}

/// Criterion 3: in a source the id is that of the source, and in each instance it becomes
/// the entity of that instance.
#[test]
fn req_scene_022_each_instance_names_its_own_entity() {
    let mut world = world_with_door(vec![(ROOM, room())]);
    let house = scene(
        "House",
        vec![
            entity(1, "First").with_instance(ROOM),
            entity(2, "Second").with_instance(ROOM),
        ],
    );

    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &house).expect("spawns");

    assert_eq!(warnings, []);
    for instance in [id(1), id(2)] {
        let door = derived_id(instance, &[id(21)]);
        assert_eq!(switch_of(&world, door), derived_id(instance, &[id(22)]));
    }
}

/// Criterion 3, two levels down: a house with a room is itself placed two times.
#[test]
fn req_scene_022_an_instance_inside_an_instance_names_its_own_entity() {
    let house = scene("House", vec![entity(5, "Room").with_instance(ROOM)]);
    let mut world = world_with_door(vec![(ROOM, room()), ("house.scene.json", house)]);
    let street = scene(
        "Street",
        vec![
            entity(1, "First").with_instance("house.scene.json"),
            entity(2, "Second").with_instance("house.scene.json"),
        ],
    );

    SceneSpawner::spawn(&mut world, &street).expect("spawns");

    for instance in [id(1), id(2)] {
        let door = derived_id(instance, &[id(5), id(21)]);
        assert_eq!(
            switch_of(&world, door),
            derived_id(instance, &[id(5), id(22)])
        );
    }
}

/// Criterion 4: an id that no entity of the scene has gives one warning with the entity
/// and the component. The component is left out and the rest is spawned.
#[test]
fn req_scene_022_an_unknown_id_gives_one_warning_and_no_component() {
    let mut world = world_with_door(no_scenes());
    let mut rooms = scene("Room", vec![door(21, 99), entity(22, "Switch")]);
    rooms
        .set_component(id(21), "Health", &Health { points: 2 })
        .expect("the door is in the scene");

    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &rooms).expect("spawns");

    assert_eq!(warnings.len(), 1);
    let warning = &warnings[0];
    assert_eq!(
        (warning.entity_id, warning.entity.as_str()),
        (id(21), "Door")
    );
    assert_eq!(warning.component, "Door");
    let SpawnProblem::InvalidData(reason) = &warning.problem else {
        panic!("{:?}", warning.problem);
    };
    assert!(reason.contains(&id(99).to_string()), "{reason}");
    let door = entity_of(&world, id(21));
    assert!(world.get::<Door>(door).is_none());
    assert_eq!(world.get::<Health>(door), Some(&Health { points: 2 }));
    assert_eq!(count(&mut world), 2);
}

/// As built, and not what the note of the requirement says: an id that is not of the source
/// is left as it is, so it names an entity that the scene that is spawned has written with
/// that id.
#[test]
fn req_scene_022_an_id_that_is_not_of_the_source_is_left_as_it_is() {
    let lone = scene("Lone", vec![door(21, 3)]);
    let mut world = world_with_door(vec![("lone.scene.json", lone)]);
    let outer = scene(
        "Outer",
        vec![
            entity(1, "Instance").with_instance("lone.scene.json"),
            entity(3, "Switch"),
        ],
    );

    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &outer).expect("spawns");

    assert_eq!(warnings, []);
    assert_eq!(switch_of(&world, derived_id(id(1), &[id(21)])), id(3));
}

/// The note of the requirement: a scene sets such a field of an instance with a change,
/// with an id of its own.
#[test]
fn req_scene_022_a_change_sets_the_field_with_an_id_of_the_scene_around() {
    let mut world = world_with_door(vec![(ROOM, room())]);
    let mut change = OverrideData::of(&[id(21)]);
    let data = ComponentData(json!({ "switch": id(3) }));
    change.set.insert("Door".to_owned(), data);
    let house = scene(
        "House",
        vec![
            entity(1, "Room").with_instance(ROOM).with_override(change),
            entity(3, "Lever"),
        ],
    );

    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &house).expect("spawns");

    assert_eq!(warnings, []);
    assert_eq!(switch_of(&world, derived_id(id(1), &[id(21)])), id(3));
}

/// With REQ-SCENE-024: each instance from code names its own entity.
#[test]
fn req_scene_022_an_instance_from_code_names_its_own_entity() {
    let mut world = world_with_door(no_scenes());
    for instance in [id(1), id(2)] {
        SceneSpawner::spawn_instance(&mut world, &room(), instance, Transform::default())
            .expect("spawns");
    }

    for instance in [id(1), id(2)] {
        let door = derived_id(instance, &[id(21)]);
        assert_eq!(switch_of(&world, door), derived_id(instance, &[id(22)]));
    }
}

/// The field is written as the id, and it is not read where no scene is spawned.
#[test]
fn req_scene_022_the_field_is_written_as_the_id() {
    let mut world = World::new();
    let switch = world.spawn_empty();
    let door = Door {
        switch: EntityRef::new(id(22), switch),
    };

    let written = serde_json::to_value(&door).expect("a Door is written");

    assert_eq!(written, json!({ "switch": id(22) }));
    let read = serde_json::from_value::<Door>(written);
    let reason = read.expect_err("no scene is being spawned").to_string();
    assert!(reason.contains("no scene is being spawned"), "{reason}");
}
