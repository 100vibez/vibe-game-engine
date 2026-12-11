//! The runtime scene that is built from a text scene (REQ-SCENE-026), and the header of its
//! bytes (REQ-SCENE-027, criterion 7).

use std::collections::HashMap;

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_core::ecs::World;
use vibe_core::Transform;
use vibe_scene::{
    derived_id, BuiltScene, ComponentData, ComponentRegistry, EncodedComponent, EntityData,
    EntityRef, OverrideData, RuntimeEntity, RuntimeScene, SceneDocument, SceneError, SceneSources,
    SceneSpawner, SpawnProblem, RUNTIME_SCENE_VERSION,
};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Health {
    current: u32,
    max: u32,
}
vibe_core::component!(Health);

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Door {
    switch: EntityRef,
}
vibe_core::component!(Door);

/// A type whose text leaves a field out, so that its bytes do not give it back.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Label {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}
vibe_core::component!(Label);

fn registry() -> ComponentRegistry {
    let mut registry = ComponentRegistry::new();
    registry.register::<Health>("Health");
    registry.register::<Door>("Door");
    registry.register::<Label>("Label");
    registry.register_setting("Ambient");
    registry
}

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

fn entity(number: u128, name: &str) -> EntityData {
    EntityData::with_id(id(number), name)
}

fn with(entity: EntityData, name: &str, data: Value) -> EntityData {
    entity.with_component(name, ComponentData::from(data))
}

fn health(current: u32) -> Value {
    json!({ "current": current, "max": 100 })
}

fn scene(name: &str, entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new(name);
    scene.id = id(1000);
    scene.entities = entities;
    scene
}

/// Sources from memory. A path that is not listed is a file that is not found.
fn sources(scenes: Vec<(&str, SceneDocument)>) -> SceneSources {
    let scenes: HashMap<String, SceneDocument> = scenes
        .into_iter()
        .map(|(path, scene)| (path.to_owned(), scene))
        .collect();
    SceneSources::new(move |path| {
        let found = scenes.get(path).cloned();
        found.ok_or_else(|| SceneError::Io(std::io::ErrorKind::NotFound.into()))
    })
}

fn build(scene: &SceneDocument, sources: &SceneSources) -> BuiltScene {
    RuntimeScene::build(scene, sources, &registry()).expect("the scene is built")
}

fn alone(scene: &SceneDocument) -> BuiltScene {
    build(scene, &sources(Vec::new()))
}

fn names(built: &BuiltScene) -> Vec<&str> {
    let entities = built.scene.entities.iter();
    entities.map(|entity| entity.name.as_str()).collect()
}

fn found<'a>(built: &'a BuiltScene, name: &str) -> &'a RuntimeEntity {
    let mut entities = built.scene.entities.iter();
    entities
        .find(|entity| entity.name == name)
        .expect("the entity is in the runtime scene")
}

fn component<'a>(entity: &'a RuntimeEntity, name: &str) -> &'a EncodedComponent {
    let mut components = entity.components.iter();
    let found = components.find(|(component, _)| component == name);
    &found.expect("the entity has the component").1
}

/// The bytes that the registry makes of the same data, outside a scene.
fn bytes_of(name: &str, data: &Value) -> EncodedComponent {
    registry()
        .encode(name, data)
        .expect("the data is encoded")
        .data
}

fn problems(built: &BuiltScene) -> Vec<(&str, &str, &SpawnProblem)> {
    let warnings = built.warnings.iter();
    warnings
        .map(|w| (w.entity.as_str(), w.component.as_str(), &w.problem))
        .collect()
}

/// A tree with a trunk (11), and a crown (12) under it that has a door to the trunk.
fn tree() -> SceneDocument {
    let trunk = with(entity(11, "Trunk"), "Health", health(50));
    let crown = with(entity(12, "Crown"), "Door", json!({ "switch": id(11) }));
    scene("Tree", vec![trunk, crown.with_parent(id(11))])
}

/// A level with a ground (1) and an instance (2) of the tree, which changes the health of
/// the trunk.
fn level() -> SceneDocument {
    let mut change = OverrideData::of(&[id(11)]);
    change.set.insert(
        "Health".to_owned(),
        ComponentData::from(json!({ "current": 7 })),
    );
    let maple = entity(2, "Maple")
        .with_instance("tree.scene.json")
        .with_override(change);
    scene(
        "Level",
        vec![with(entity(1, "Ground"), "Health", health(100)), maple],
    )
}

/// Criterion 3: the runtime scene has no instance. The entities of the source are in it,
/// with their derived ids, the change of the instance applied, and the reference pointing
/// at the derived id.
#[test]
fn req_scene_026_the_entities_of_an_instance_are_in_the_runtime_scene() {
    let level = level();
    let built = build(&level, &sources(vec![("tree.scene.json", tree())]));

    assert_eq!(
        (built.scene.id, built.scene.name.as_str()),
        (id(1000), "Level")
    );
    assert_eq!(names(&built), ["Ground", "Maple", "Trunk", "Crown"]);
    assert!(built.warnings.is_empty(), "{:?}", built.warnings);
    let (trunk, crown) = (found(&built, "Trunk"), found(&built, "Crown"));
    let trunk_id = derived_id(id(2), &[id(11)]);
    assert_eq!(trunk.id, trunk_id);
    assert_eq!(crown.id, derived_id(id(2), &[id(12)]));
    // The root of the source is under the instance, and the crown under the trunk.
    assert_eq!((trunk.parent, crown.parent), (Some(id(2)), Some(trunk_id)));
    assert_eq!(component(trunk, "Health"), &bytes_of("Health", &health(7)));
    // The door names the trunk of this instance: its 16 bytes follow their length.
    let EncodedComponent::Binary(door) = component(crown, "Door") else {
        panic!("the door is not binary");
    };
    assert_eq!(&door[1..], trunk_id.as_bytes());
}

/// Criterion 3: loading reads no other scene. The runtime scene that is read back from its
/// bytes is the one that was built, and it names no scene.
#[test]
fn req_scene_026_the_bytes_give_the_runtime_scene_back() {
    let built = build(&level(), &sources(vec![("tree.scene.json", tree())]));

    let bytes = built.scene.to_bytes().expect("the scene is written");
    let back = RuntimeScene::from_bytes(&bytes).expect("the scene is read");

    assert_eq!(back, built.scene);
    assert!(!bytes.windows(4).any(|part| part == b"tree"));
}

/// The name, the parent, the transform and the tags of an entity are carried, and a setting
/// of the scene is carried as its text.
#[test]
fn req_scene_026_an_entity_keeps_what_the_text_scene_gives_it() {
    let placed = Transform {
        position: Vec3::new(1.0, 2.5, -3.0),
        rotation: Quat::from_rotation_y(0.5),
        scale: Vec3::new(2.0, 2.0, 0.5),
    };
    let mut child = entity(2, "Lamp")
        .with_parent(id(1))
        .with_tag("light")
        .with_tag("night");
    child.transform = placed;
    let settings = with(entity(1, "Room"), "Ambient", json!({ "intensity": 0.5 }));
    let built = alone(&scene("Room", vec![settings, child]));

    let back = RuntimeScene::from_bytes(&built.scene.to_bytes().expect("written")).expect("read");

    let lamp = &back.entities[1];
    assert_eq!(
        (lamp.id, lamp.name.as_str(), lamp.parent),
        (id(2), "Lamp", Some(id(1)))
    );
    assert_eq!(lamp.tags, ["light", "night"]);
    let transform = lamp.transform;
    assert_eq!(
        (transform.position, transform.rotation, transform.scale),
        (placed.position, placed.rotation, placed.scale)
    );
    let ambient = component(&back.entities[0], "Ambient");
    assert_eq!(
        ambient,
        &EncodedComponent::Text("{\"intensity\":0.5}".to_owned())
    );
}

/// Criterion 4: an entity that is not enabled is not in the runtime scene, and neither is
/// an entity under it.
#[test]
fn req_scene_026_an_entity_that_is_not_enabled_is_left_out() {
    let mut off = entity(2, "Off");
    off.enabled = false;
    let under = with(entity(3, "Under"), "Missing", json!({})).with_parent(id(2));
    let built = alone(&scene(
        "Level",
        vec![entity(1, "On"), off, under, entity(4, "Last")],
    ));

    assert_eq!(names(&built), ["On", "Last"]);
    // What is left out gives no warning.
    assert!(built.warnings.is_empty(), "{:?}", built.warnings);
}

/// Criterion 5: a scene that is not valid is not built, with the error of the spawner.
#[test]
fn req_scene_026_a_scene_that_is_not_valid_is_not_built() {
    let registry = registry();
    let none = sources(Vec::new());
    let twice = scene("Twice", vec![entity(1, "A"), entity(1, "B")]);
    let orphan = scene("Orphan", vec![entity(1, "A").with_parent(id(9))]);
    let lost = scene(
        "Lost",
        vec![entity(1, "A").with_instance("none.scene.json")],
    );

    let twice = RuntimeScene::build(&twice, &none, &registry);
    let orphan = RuntimeScene::build(&orphan, &none, &registry);
    let lost = RuntimeScene::build(&lost, &none, &registry);

    assert!(
        matches!(twice, Err(SceneError::DuplicateEntity { .. })),
        "{twice:?}"
    );
    assert!(
        matches!(orphan, Err(SceneError::DanglingParent { .. })),
        "{orphan:?}"
    );
    assert!(matches!(lost, Err(SceneError::Instance { .. })), "{lost:?}");
}

/// Criterion 6: what the spawner would give as a warning is returned as values. A component
/// that cannot be read is not in the runtime scene; one with a field too many is.
#[test]
fn req_scene_026_the_warnings_of_the_spawner_are_values() {
    let hero = with(
        entity(1, "Hero"),
        "Health",
        json!({ "current": 80, "max": 100, "armour": 3 }),
    );
    let hero = with(hero, "Wings", json!({}));
    let hero = with(hero, "Door", json!({ "switch": id(99) }));
    let mut change = OverrideData::of(&[id(77)]);
    change
        .set
        .insert("Health".to_owned(), ComponentData::from(health(1)));
    let maple = entity(2, "Maple")
        .with_instance("tree.scene.json")
        .with_override(change);
    let level = scene("Level", vec![hero, maple]);
    let built = build(&level, &sources(vec![("tree.scene.json", tree())]));

    // They are the warnings of the spawner for the same scene, in the same order.
    let mut world = World::new();
    world.insert_resource(sources(vec![("tree.scene.json", tree())]));
    let (_, spawned) = SceneSpawner::spawn_with(&mut world, &level, &registry()).expect("spawned");
    assert_eq!(built.warnings, spawned);
    let problems = problems(&built);
    assert_eq!(problems.len(), 4, "{problems:?}");
    let has = |entity: &str, component: &str, check: fn(&SpawnProblem) -> bool| {
        let mut all = problems.iter();
        all.any(|(e, c, problem)| (*e, *c) == (entity, component) && check(problem))
    };
    assert!(has("Hero", "Wings", |p| *p == SpawnProblem::UnknownComponent));
    assert!(has("Hero", "Door", |p| matches!(
        p,
        SpawnProblem::InvalidData(_)
    )));
    assert!(has("Hero", "Health", |p| *p
        == SpawnProblem::UnknownField("armour".to_owned())));
    assert!(has("Maple", "", |p| matches!(
        p,
        SpawnProblem::ChangeOfMissingEntity(_)
    )));
    let hero = found(&built, "Hero");
    let carried: Vec<&str> = hero
        .components
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(carried, ["Health"]);
    assert_eq!(component(hero, "Health"), &bytes_of("Health", &health(80)));
}

/// A component whose bytes do not give it back is carried as text, and the build says which
/// one and why (REQ-SCENE-027). It is not a warning.
#[test]
fn req_scene_026_a_component_that_is_carried_as_text_is_reported() {
    let built = alone(&scene(
        "Level",
        vec![with(entity(1, "Sign"), "Label", json!({}))],
    ));

    assert!(built.warnings.is_empty(), "{:?}", built.warnings);
    let [kept] = built.kept_as_text.as_slice() else {
        panic!("{:?}", built.kept_as_text);
    };
    assert_eq!(
        (
            kept.entity_id,
            kept.entity.as_str(),
            kept.component.as_str()
        ),
        (id(1), "Sign", "Label")
    );
    assert!(!kept.why.is_empty());
    let sign = found(&built, "Sign");
    assert_eq!(
        component(sign, "Label"),
        &EncodedComponent::Text("{}".to_owned())
    );
}

/// Criteria 7 and 8: two builds of the same scene give the same bytes, and the text scene
/// is the same after the build as before.
#[test]
fn req_scene_026_the_same_scene_gives_the_same_bytes() {
    let level = level();
    let before = level.to_json().expect("the scene is written");
    let bytes = || {
        let built = build(&level, &sources(vec![("tree.scene.json", tree())]));
        built
            .scene
            .to_bytes()
            .expect("the runtime scene is written")
    };

    let (first, second) = (bytes(), bytes());

    assert_eq!(first, second);
    assert_eq!(level.to_json().expect("the scene is written"), before);
    // Another value in the scene gives other bytes.
    let other = scene(
        "Level",
        vec![with(entity(1, "Ground"), "Health", health(99))],
    );
    assert_ne!(alone(&other).scene.to_bytes().expect("written"), first);
}

/// REQ-SCENE-027, criterion 7: the bytes name the version of the form, the encoding and the
/// version of the encoding, before the scene.
#[test]
fn req_scene_027_the_bytes_name_the_encoding_and_its_version() {
    let bytes = alone(&scene("Level", vec![entity(1, "A")]))
        .scene
        .to_bytes()
        .expect("written");

    assert_eq!(&bytes[..4], b"VSCN");
    assert_eq!(bytes[4..8], RUNTIME_SCENE_VERSION.to_le_bytes());
    assert_eq!(bytes[8], 8);
    assert_eq!(&bytes[9..17], b"postcard");
    assert_eq!(bytes[17..21], 1u32.to_le_bytes());
}

/// Bytes that are not a runtime scene of this version and this encoding are refused, with a
/// text that says which of the two is different.
#[test]
fn req_scene_026_bytes_of_another_form_are_refused() {
    let bytes = alone(&scene("Level", vec![entity(1, "A")]))
        .scene
        .to_bytes()
        .expect("written");
    let changed = |at: usize, to: u8| {
        let mut bytes = bytes.clone();
        bytes[at] = to;
        bytes
    };
    let mut longer = bytes.clone();
    longer.push(0);
    let refused = |bytes: &[u8]| match RuntimeScene::from_bytes(bytes) {
        Err(SceneError::RuntimeScene(why)) => why,
        other => panic!("{other:?}"),
    };

    assert!(refused(&changed(0, b'X')).contains("not a runtime scene"));
    assert!(refused(&changed(4, 200)).contains("version 200"));
    assert!(refused(&changed(9, b'q')).contains("'qostcard'"));
    assert!(refused(&changed(17, 2)).contains("'postcard' 2"));
    assert!(refused(&bytes[..12]).contains("cut short"));
    assert!(refused(&bytes[..bytes.len() - 2]).contains("damaged"));
    assert!(refused(&longer).contains("left over"));
    assert!(refused(&[]).contains("not a runtime scene"));
}
