//! The changes that an instance makes to the entities of its source (REQ-SCENE-020).

use std::sync::{Arc, Mutex};

use super::*;
use glam::{Quat, Vec3};
use serde_json::json;
use vibe_scene::{derived_id, ComponentData, OverrideData, SpawnProblem, SpawnWarning};

/// A component with two fields, registered as `Body`.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Body {
    mass: u32,
    height: u32,
}
component!(Body);

const CRATE: &str = "crate.vscene";
const SHELF: &str = "shelf.vscene";

/// The scene of a crate: a box (11) with a body and health, and a lid (12) on it.
fn crate_scene(mass: u32) -> SceneDocument {
    let lid = entity(12, "Lid")
        .with_parent(id(11))
        .with_transform(Transform::from_xyz(0.0, 1.0, 0.0));
    let mut scene = scene("Crate", vec![entity(11, "Box"), lid]);
    let body = Body { mass, height: 2 };
    scene.set_component(id(11), "Body", &body).expect("the box");
    let health = Health { points: 3 };
    scene
        .set_component(id(11), "Health", &health)
        .expect("the box");
    scene
}

fn data(value: serde_json::Value) -> ComponentData {
    ComponentData::from(value)
}

/// A scene with one instance (1) of the crate, with these changes.
fn room(changes: Vec<OverrideData>) -> SceneDocument {
    let instance = entity(1, "Crate by the door").with_instance(CRATE);
    let instance = changes
        .into_iter()
        .fold(instance, EntityData::with_override);
    scene("Room", vec![instance])
}

/// Spawns a scene into a world with these sources. Returns the world and the warnings.
fn spawn(scenes: Vec<(&str, SceneDocument)>, scene: &SceneDocument) -> (World, Vec<SpawnWarning>) {
    let mut world = world(scenes);
    let mut registry = world.resource_mut::<ComponentRegistry>();
    registry.register::<Body>("Body");
    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, scene).expect("the scene spawns");
    (world, warnings)
}

fn spawn_room(changes: Vec<OverrideData>) -> (World, Vec<SpawnWarning>) {
    spawn(vec![(CRATE, crate_scene(5))], &room(changes))
}

/// The box and the lid of the instance 1.
fn box_and_lid(world: &World) -> (Entity, Entity) {
    let of = |source: u128| entity_of(world, derived_id(id(1), &[id(source)]));
    (of(11), of(12))
}

fn body(world: &World, entity: Entity) -> Option<(u32, u32)> {
    world
        .get::<Body>(entity)
        .map(|body| (body.mass, body.height))
}

/// A scene with an instance that has two changes, with the fields in another order than
/// the engine writes them.
const WITH_CHANGES: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-0000000000f0",
    "name": "Room",
    "entities": [{
        "id": "00000000-0000-0000-0000-000000000001",
        "name": "Shelf",
        "instance": {
            "scene": "shelf.vscene",
            "overrides": [
                {
                    "entity": ["00000000-0000-0000-0000-000000000015", "00000000-0000-0000-0000-00000000000b"],
                    "remove": ["Health"],
                    "add": { "Zeta": { "b": 1, "a": 2 }, "Alpha": {} },
                    "set": { "Body": { "mass": 9 } },
                    "enabled": false,
                    "scale": [2.0, 2.0, 2.0],
                    "name": "Heavy box"
                },
                { "entity": ["00000000-0000-0000-0000-000000000015"], "position": [1.0, 0.0, 0.0] }
            ]
        }
    }]
}"#;

/// Criteria 1 and 9: an instance has a list `overrides`, and each entry names an entity by
/// the ids on the way to it. Writing a scene that was read gives the same bytes.
#[test]
fn req_scene_020_the_changes_are_read_and_written_in_a_fixed_order() {
    let scene = SceneDocument::from_json(WITH_CHANGES).expect("the scene is read");
    let instance = scene.entities[0].instance.as_ref().expect("an instance");
    assert_eq!(instance.overrides.len(), 2);
    let first = &instance.overrides[0];
    assert_eq!(first.entity, [id(21), id(11)]);
    assert_eq!(first.name.as_deref(), Some("Heavy box"));
    assert_eq!(first.scale, Some(Vec3::splat(2.0)));
    assert_eq!(
        (first.position, first.rotation, first.enabled),
        (None, None, Some(false))
    );
    assert_eq!(first.remove, ["Health"]);
    assert_eq!(instance.overrides[1].position, Some(Vec3::X));

    let written = scene.to_json().expect("the scene is written");
    let again = SceneDocument::from_json(&written).expect("the text is read");
    assert_eq!(again.to_json().expect("written again"), written);
    assert_eq!(again.entities[0].instance, scene.entities[0].instance);
    // The text of the list: from its name to the transform of the instance itself.
    let part = |name: &str| written.find(name).expect("the field is written");
    let changes = &written[part("\"overrides\"")..part("\"transform\"")];
    let place = |part: &str| {
        changes
            .find(part)
            .unwrap_or_else(|| panic!("{part} in {written}"))
    };
    let order = [
        "\"entity\"",
        "\"name\"",
        "\"scale\"",
        "\"enabled\"",
        "\"set\"",
        "\"add\"",
        "\"Alpha\"",
        "\"Zeta\"",
        "\"remove\"",
    ];
    assert!(order.map(place).is_sorted(), "{written}");
    // A part that is left out is not written.
    assert_eq!(changes.matches("\"rotation\"").count(), 0);
}

/// Criterion 2: the fields that a change names take its values, and the other fields keep
/// the values of the source. Nothing else changes, and there is no warning.
#[test]
fn req_scene_020_a_change_sets_fields_of_a_component() {
    let mut change = OverrideData::of(&[id(11)]);
    change
        .set
        .insert("Body".to_owned(), data(json!({ "mass": 8 })));
    let (world, warnings) = spawn_room(vec![change]);

    let (the_box, lid) = box_and_lid(&world);
    assert_eq!(warnings, []);
    assert_eq!(body(&world, the_box), Some((8, 2)));
    assert_eq!(world.get::<Health>(the_box), Some(&Health { points: 3 }));
    assert_eq!(world.get::<Name>(the_box).map(Name::as_str), Some("Box"));
    assert_eq!(body(&world, lid), None);

    // Without a change, the entity has the values of the source.
    let (plain, _) = spawn_room(Vec::new());
    assert_eq!(body(&plain, box_and_lid(&plain).0), Some((5, 2)));
}

/// Criterion 3: a change adds a component that the entity does not have in the source,
/// and removes one that it has.
#[test]
fn req_scene_020_a_change_adds_and_removes_components() {
    let mut on_lid = OverrideData::of(&[id(12)]);
    on_lid
        .add
        .insert("Health".to_owned(), data(json!({ "points": 1 })));
    let mut on_box = OverrideData::of(&[id(11)]);
    on_box.remove.push("Health".to_owned());
    let (world, warnings) = spawn_room(vec![on_lid, on_box]);

    let (the_box, lid) = box_and_lid(&world);
    assert_eq!(warnings, []);
    assert_eq!(world.get::<Health>(lid), Some(&Health { points: 1 }));
    assert_eq!(world.get::<Health>(the_box), None);
    assert_eq!(body(&world, the_box), Some((5, 2)));
}

/// Criterion 4: a change sets the name, the position, the rotation and the scale, each
/// alone.
#[test]
fn req_scene_020_a_change_sets_the_name_and_the_transform_each_alone() {
    let turn = Quat::from_rotation_y(1.0);
    let lid_with = |change: OverrideData| {
        let (world, warnings) = spawn_room(vec![change]);
        assert_eq!(warnings, []);
        let lid = world
            .resource::<EntityIdMap>()
            .get_entity(derived_id(id(1), &[id(12)]))?;
        let name = world.get::<Name>(lid)?.as_str().to_owned();
        let at = world.get::<Transform>(lid)?;
        Some((name, at.position, at.rotation, at.scale))
    };
    let of_lid = || OverrideData::of(&[id(12)]);
    let source = ("Lid".to_owned(), Vec3::Y, Quat::IDENTITY, Vec3::ONE);
    assert_eq!(lid_with(of_lid()), Some(source.clone()));

    let name = OverrideData {
        name: Some("Cover".to_owned()),
        ..of_lid()
    };
    assert_eq!(
        lid_with(name),
        Some(("Cover".to_owned(), source.1, source.2, source.3))
    );
    let position = OverrideData {
        position: Some(Vec3::Z),
        ..of_lid()
    };
    assert_eq!(
        lid_with(position),
        Some((source.0.clone(), Vec3::Z, source.2, source.3))
    );
    let rotation = OverrideData {
        rotation: Some(turn),
        ..of_lid()
    };
    assert_eq!(
        lid_with(rotation),
        Some((source.0.clone(), source.1, turn, source.3))
    );
    let scale = OverrideData {
        scale: Some(Vec3::splat(3.0)),
        ..of_lid()
    };
    assert_eq!(
        lid_with(scale),
        Some((source.0.clone(), source.1, source.2, Vec3::splat(3.0)))
    );
}

/// Criterion 4: a change switches an entity off. It is not spawned (REQ-SCENE-004), and
/// the box of the same instance is.
#[test]
fn req_scene_020_a_change_sets_enabled() {
    let disabled = OverrideData {
        enabled: Some(false),
        ..OverrideData::of(&[id(12)])
    };
    let (mut world, warnings) = spawn_room(vec![disabled]);
    assert_eq!(warnings, []);
    assert_eq!(count(&mut world), 2);
    let ids = world.resource::<EntityIdMap>();
    assert_eq!(ids.get_entity(derived_id(id(1), &[id(12)])), None);
    assert!(ids.get_entity(derived_id(id(1), &[id(11)])).is_some());
}

/// Criterion 5: a value that no change names follows the source. When the source changes,
/// the next spawn has the new value, and the changed value stays.
#[test]
fn req_scene_020_a_value_that_is_not_changed_follows_the_source() {
    let source = Arc::new(Mutex::new(crate_scene(5)));
    let read = Arc::clone(&source);
    let sources = move || {
        let read = Arc::clone(&read);
        SceneSources::new(move |_| Ok(read.lock().expect("the source").clone()))
    };
    let mut change = OverrideData::of(&[id(11)]);
    change
        .set
        .insert("Body".to_owned(), data(json!({ "height": 4 })));
    let room = room(vec![change]);
    let spawned_body = |sources: SceneSources| {
        let mut world = world(no_scenes());
        world.insert_resource(sources);
        world
            .resource_mut::<ComponentRegistry>()
            .register::<Body>("Body");
        SceneSpawner::spawn(&mut world, &room).expect("the room spawns");
        body(&world, box_and_lid(&world).0)
    };

    assert_eq!(spawned_body(sources()), Some((5, 4)));
    *source.lock().expect("the source") = crate_scene(6);
    assert_eq!(spawned_body(sources()), Some((6, 4)));
}

/// Criteria 1 and 6: a change names an entity of an instance inside the source by the ids
/// on the way, and a change of an outer scene wins over a change of the same value in an
/// inner one. A value that only the inner scene changes keeps that change.
#[test]
fn req_scene_020_a_change_of_an_outer_scene_wins() {
    let mut inner = OverrideData::of(&[id(11)]);
    inner
        .set
        .insert("Body".to_owned(), data(json!({ "mass": 7, "height": 3 })));
    inner.name = Some("Shelf box".to_owned());
    let slot = entity(21, "Slot").with_instance(CRATE).with_override(inner);
    let shelf = scene("Shelf", vec![slot]);

    let mut outer = OverrideData::of(&[id(21), id(11)]);
    outer
        .set
        .insert("Body".to_owned(), data(json!({ "mass": 9 })));
    let on_slot = OverrideData {
        name: Some("Top slot".to_owned()),
        ..OverrideData::of(&[id(21)])
    };
    let top = entity(1, "Shelf")
        .with_instance(SHELF)
        .with_override(outer)
        .with_override(on_slot);
    let scenes = vec![(CRATE, crate_scene(5)), (SHELF, shelf)];
    let (world, warnings) = spawn(scenes, &scene("Room", vec![top]));

    assert_eq!(warnings, []);
    let the_box = entity_of(&world, derived_id(id(1), &[id(21), id(11)]));
    assert_eq!(body(&world, the_box), Some((9, 3)));
    assert_eq!(
        world.get::<Name>(the_box).map(Name::as_str),
        Some("Shelf box")
    );
    let slot = entity_of(&world, derived_id(id(1), &[id(21)]));
    assert_eq!(world.get::<Name>(slot).map(Name::as_str), Some("Top slot"));
}

/// Criterion 7: a change that names an entity or a component that the source does not
/// have gives one warning each, as a value, and the rest is spawned.
#[test]
fn req_scene_020_a_change_of_something_that_is_missing_gives_one_warning() {
    let no_entity = OverrideData {
        name: Some("Nobody".to_owned()),
        ..OverrideData::of(&[id(77)])
    };
    // The lid is no instance, so nothing is under it.
    let under_the_lid = OverrideData::of(&[id(12), id(11)]);
    let mut no_component = OverrideData::of(&[id(12)]);
    no_component
        .set
        .insert("Body".to_owned(), data(json!({ "mass": 1 })));
    no_component.remove.push("Health".to_owned());
    no_component.name = Some("Cover".to_owned());
    let (mut world, warnings) = spawn_room(vec![no_entity, under_the_lid, no_component]);

    let lid = derived_id(id(1), &[id(12)]);
    let of_component = |component: &str| SpawnWarning {
        entity_id: lid,
        entity: "Cover".to_owned(),
        component: component.to_owned(),
        problem: SpawnProblem::ChangeOfMissingComponent {
            instance: "Crate by the door".to_owned(),
        },
    };
    let of_entity = |way: &[Uuid]| SpawnWarning {
        entity_id: id(1),
        entity: "Crate by the door".to_owned(),
        component: String::new(),
        problem: SpawnProblem::ChangeOfMissingEntity(way.to_vec()),
    };
    let expected = [
        of_component("Body"),
        of_component("Health"),
        of_entity(&[id(77)]),
        of_entity(&[id(12), id(11)]),
    ];
    assert_eq!(warnings, expected);
    let text = warnings[0].to_string();
    assert!(
        text.contains("Crate by the door") && text.contains("Cover") && text.contains("Body"),
        "{text}"
    );
    assert!(warnings[2].to_string().contains(&id(77).to_string()));

    assert_eq!(count(&mut world), 3);
    assert_eq!(
        world.get::<Name>(entity_of(&world, lid)).map(Name::as_str),
        Some("Cover")
    );
}

/// Criterion 8: a component that was changed or added is read through the registry like
/// any other, with the same warnings.
#[test]
fn req_scene_020_a_changed_component_is_read_through_the_registry() {
    let mut change = OverrideData::of(&[id(11)]);
    change
        .set
        .insert("Body".to_owned(), data(json!({ "weight": 8 })));
    change
        .set
        .insert("Health".to_owned(), data(json!({ "points": "many" })));
    change.add.insert("Wings".to_owned(), data(json!({})));
    let (world, warnings) = spawn_room(vec![change]);

    let problems: Vec<(&str, &SpawnProblem)> = warnings
        .iter()
        .map(|warning| (warning.component.as_str(), &warning.problem))
        .collect();
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert_eq!(
        problems[0],
        ("Body", &SpawnProblem::UnknownField("weight".to_owned()))
    );
    assert!(matches!(
        problems[1],
        ("Health", SpawnProblem::InvalidData(_))
    ));
    assert_eq!(problems[2], ("Wings", &SpawnProblem::UnknownComponent));
    assert!(warnings.iter().all(|warning| warning.entity == "Box"));

    let (the_box, _) = box_and_lid(&world);
    assert_eq!(body(&world, the_box), Some((5, 2)));
    assert_eq!(world.get::<Health>(the_box), None);
}
