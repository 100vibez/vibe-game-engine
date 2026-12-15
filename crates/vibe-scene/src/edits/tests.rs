//! A change of a scene, compared entity by entity (REQ-SCENE-046), and put on a spawned scene
//! value by value (REQ-SCENE-047).

use glam::{Quat, Vec3};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::{Name, Parent, ParentId, Transform};
use vibe_renderer::{Material, PointLight};

use super::*;
use crate::{ComponentData, EntityData, EntityIdMap, SceneDocument, SceneSpawner, Tags};

/// A scene with a lamp, a crate under the lamp, and a camera.
fn yard() -> SceneDocument {
    let mut scene = SceneDocument::new("Yard");
    let lamp = EntityData::new("Lamp")
        .with_transform(Transform::from_xyz(0.0, 3.0, 0.0))
        .with_component("PointLight", data(&PointLight::new(Vec3::ONE, 10.0)));
    let lamp_id = lamp.id;
    let crate_box = EntityData::new("Crate")
        .with_parent(lamp_id)
        .with_component("Material", data(&Material::default()));
    let camera = EntityData::new("Camera");
    scene.entities = vec![lamp, crate_box, camera];
    scene
}

fn data<T: serde::Serialize>(value: &T) -> ComponentData {
    ComponentData::from_value(value).expect("the component is written")
}

/// The field `field` of the component `name` of the `index`th entity.
fn set_field(scene: &mut SceneDocument, index: usize, name: &str, field: &str, value: Value) {
    let component = scene.entities[index].components.get_mut(name);
    component.expect("the component").set(field, value);
}

// --- REQ-SCENE-046: the comparison -------------------------------------------------------

#[test]
fn req_scene_046_a_changed_field_is_a_merge_patch_of_that_field() {
    let before = yard();
    let mut after = before.clone();
    set_field(&mut after, 0, "PointLight", "intensity", json!(4.5));

    let changes = SceneEdit::between(&before, &after);

    assert_eq!(changes.added, []);
    assert_eq!(changes.removed, Vec::<Uuid>::new());
    let mut lamp = EntityEdit::new(before.entities[0].id);
    lamp.set
        .insert("PointLight".into(), json!({ "intensity": 4.5 }));
    assert_eq!(changes.changed, [lamp]);
    assert_eq!(changes.scene, before.id);
}

#[test]
fn req_scene_046_each_part_that_changed_and_no_other() {
    let before = yard();
    let mut after = before.clone();
    let lamp = &mut after.entities[0];
    lamp.name = "Lantern".into();
    lamp.tags = vec!["light".into()];
    lamp.transform.position.x = 2.0;
    lamp.components.remove("PointLight");
    lamp.components
        .insert("Material".into(), data(&Material::default()));
    after.entities[1].parent = None;
    after.entities[2].transform.rotation = Quat::from_rotation_y(1.0);

    let changed = SceneEdit::between(&before, &after).changed;

    assert_eq!(changed.len(), 3);
    let lamp = &changed[0];
    assert_eq!(lamp.name.as_deref(), Some("Lantern"));
    assert_eq!(lamp.tags.as_deref(), Some(&["light".to_owned()][..]));
    assert_eq!(lamp.position, Some(Vec3::new(2.0, 3.0, 0.0)));
    assert_eq!((lamp.rotation, lamp.scale), (None, None));
    assert_eq!(lamp.remove, ["PointLight"]);
    let material = &lamp.set["Material"];
    assert_eq!(material, after.entities[0].components["Material"].as_json());
    assert_eq!(
        changed[1].parent,
        Some(None),
        "the crate is under no parent"
    );
    assert!(changed[2].moves_only() && changed[2].rotation.is_some());
}

#[test]
fn req_scene_046_enabling_and_disabling_add_and_remove_entities() {
    let mut before = yard();
    before.entities[2].enabled = false;
    let mut after = before.clone();
    after.entities[0].enabled = false;
    after.entities[2].enabled = true;
    let new = EntityData::new("New");
    after.entities.push(new.clone());

    let changes = SceneEdit::between(&before, &after);

    // The crate goes with the lamp, its parent.
    let removed = vec![after.entities[0].id, after.entities[1].id];
    assert_eq!(changes.removed, removed);
    assert_eq!(changes.added, [after.entities[2].clone(), new]);
    assert!(changes.changed.is_empty());
}

#[test]
fn req_scene_046_an_instance_of_another_scene_is_added_again() {
    let mut before = yard();
    before.entities[2] = before.entities[2].clone().with_instance("Scenes/A.vscene");
    let mut after = before.clone();
    after.entities[2] = after.entities[2].clone().with_instance("Scenes/B.vscene");
    let changes = SceneEdit::between(&before, &after);
    let id = before.entities[2].id;
    assert_eq!(changes.added, [after.entities[2].clone()]);
    assert_eq!(changes.removed, [id]);
}

#[test]
fn req_scene_046_the_same_scene_gives_no_change() {
    let scene = yard();
    assert!(SceneEdit::between(&scene, &scene.clone()).is_empty());
    let entity = &scene.entities[0];
    assert_eq!(EntityEdit::between(entity, entity), None);
    let place = entity.transform;
    assert_eq!(EntityEdit::of_transform(entity.id, &place, &place), None);
}

#[test]
fn req_scene_046_the_edit_is_written_as_json() {
    let id = Uuid::from_u128(7);
    let mut edit = EntityEdit::new(id);
    edit.parent = Some(None);
    edit.position = Some(Vec3::new(1.0, 2.0, 3.0));
    edit.set
        .insert("PointLight".into(), json!({ "intensity": 2.0 }));
    let scene = SceneEdit {
        scene: Uuid::from_u128(1),
        changed: vec![edit],
        ..SceneEdit::default()
    };
    let text = serde_json::to_string(&scene).expect("written");
    assert_eq!(
        text,
        r#"{"scene":"00000000-0000-0000-0000-000000000001","changed":[{"id":"00000000-0000-0000-0000-000000000007","parent":null,"position":[1.0,2.0,3.0],"set":{"PointLight":{"intensity":2.0}}}]}"#
    );
    assert_eq!(serde_json::from_str::<SceneEdit>(&text).ok(), Some(scene));
    let unchanged: EntityEdit =
        serde_json::from_str(r#"{"id":"00000000-0000-0000-0000-000000000007"}"#).expect("read");
    assert_eq!(unchanged.parent, None, "a parent left out is not changed");
}

#[test]
fn req_scene_046_merge_patches_follow_rfc_7386() {
    // The examples of the appendix of RFC 7386, with a patch made by `merge_patch`.
    let cases = [
        (json!({"a": "b"}), json!({"a": "c"}), json!({"a": "c"})),
        (
            json!({"a": "b"}),
            json!({"b": "c"}),
            json!({"a": null, "b": "c"}),
        ),
        (json!({"a": ["b"]}), json!({"a": "c"}), json!({"a": "c"})),
        (
            json!({"a": {"b": "c"}}),
            json!({"a": {"b": "d", "c": 1}}),
            json!({"a": {"b": "d", "c": 1}}),
        ),
        (json!(["a", "b"]), json!(["c", "d"]), json!(["c", "d"])),
        (json!({"a": "b"}), json!(["c"]), json!(["c"])),
        (
            json!({"e": null}),
            json!({"e": null, "a": 1}),
            json!({"a": 1}),
        ),
    ];
    for (before, after, patch) in cases {
        assert_eq!(merge_patch(&before, &after), patch, "{before} -> {after}");
        let mut patched = before.clone();
        apply_merge_patch(&mut patched, &patch);
        assert_eq!(patched, after, "{before} + {patch}");
    }
    let mut nested = json!({"a": {"b": 1, "c": 2}});
    apply_merge_patch(&mut nested, &json!({"a": {"c": null}}));
    assert_eq!(nested, json!({"a": {"b": 1}}));
}

// --- REQ-SCENE-047: the edit on the world -------------------------------------------------

/// The yard spawned into a world of its own; the world and the entity of each scene entity.
fn spawned(scene: &SceneDocument) -> (World, Vec<Entity>) {
    let mut world = World::new();
    SceneSpawner::spawn(&mut world, scene).expect("the scene spawns");
    let ids = world.resource::<EntityIdMap>().clone();
    let entities = scene.entities.iter();
    let entities = entities
        .filter_map(|entity| ids.get_entity(entity.id))
        .collect();
    (world, entities)
}

#[test]
fn req_scene_047_only_the_changed_values_are_set() {
    let before = yard();
    let (mut world, entities) = spawned(&before);
    // The game moved the lamp and dimmed its light.
    world
        .get_mut::<Transform>(entities[0])
        .expect("a transform")
        .position = Vec3::X * 9.0;
    world
        .get_mut::<PointLight>(entities[0])
        .expect("a light")
        .range = 99.0;
    let mut after = before.clone();
    set_field(&mut after, 0, "PointLight", "intensity", json!(4.5));
    after.entities[0].transform.scale = Vec3::splat(2.0);

    let edit = SceneEdit::between(&before, &after);
    let warnings = SceneSpawner::apply_edit(&mut world, &edit, None);

    assert_eq!(warnings, []);
    let light = world.get::<PointLight>(entities[0]).expect("a light");
    assert_eq!((light.intensity, light.range), (4.5, 99.0));
    let place = world.get::<Transform>(entities[0]).expect("a transform");
    assert_eq!(
        (place.position, place.scale),
        (Vec3::X * 9.0, Vec3::splat(2.0))
    );
}

#[test]
fn req_scene_047_name_tags_parent_and_components_are_set_and_removed() {
    let before = yard();
    let (mut world, entities) = spawned(&before);
    let mut after = before.clone();
    after.entities[1].name = "Box".into();
    after.entities[1].tags = vec!["loot".into()];
    after.entities[1].parent = Some(after.entities[2].id);
    after.entities[0].components.remove("PointLight");

    let warnings = SceneSpawner::apply_edit(&mut world, &SceneEdit::between(&before, &after), None);

    assert_eq!(warnings, []);
    let crate_box = entities[1];
    assert_eq!(world.get::<Name>(crate_box).map(Name::as_str), Some("Box"));
    assert!(world
        .get::<Tags>(crate_box)
        .is_some_and(|tags| tags.has("loot")));
    assert_eq!(
        world.get::<Parent>(crate_box).map(|p| p.0),
        Some(entities[2])
    );
    let parent_id = world.get::<ParentId>(crate_box).and_then(ParentId::get);
    assert_eq!(parent_id, Some(after.entities[2].id));
    assert!(world.get::<PointLight>(entities[0]).is_none());

    after.entities[1].parent = None;
    let again = SceneEdit::between(&before.clone(), &after);
    SceneSpawner::apply_edit(&mut world, &again, None);
    assert!(world.get::<Parent>(crate_box).is_none(), "under no parent");
}

#[test]
fn req_scene_047_what_cannot_be_used_is_a_warning_and_the_rest_applies() {
    let before = yard();
    let (mut world, entities) = spawned(&before);
    let lamp = before.entities[0].id;
    let mut edit = EntityEdit::new(lamp);
    edit.set.insert("Hinge".into(), json!({ "angle": 90 }));
    edit.set.insert(
        "PointLight".into(),
        json!({ "intensity": 3.0, "colour": 1 }),
    );
    edit.set
        .insert("AmbientLight".into(), json!({ "intensity": 1.0 }));
    edit.position = Some(Vec3::Y);
    let gone = EntityEdit {
        name: Some("Ghost".into()),
        ..EntityEdit::new(Uuid::from_u128(5))
    };
    let scene_edit = SceneEdit {
        scene: before.id,
        changed: vec![gone, edit],
        ..SceneEdit::default()
    };

    // The built-in registry knows `AmbientLight` as a setting of the scene.
    let warnings = SceneSpawner::apply_edit(&mut world, &scene_edit, None);

    let problems: Vec<&EditProblem> = warnings.iter().map(|w| &w.problem).collect();
    assert_eq!(problems.len(), 4, "{warnings:#?}");
    assert_eq!(problems[0], &EditProblem::NotInWorld);
    assert_eq!(problems[1], &EditProblem::Setting("AmbientLight".into()));
    let unknown = |name: &str, problem| EditProblem::Component {
        name: name.into(),
        problem,
    };
    assert_eq!(
        problems[2],
        &unknown("Hinge", crate::SpawnProblem::UnknownComponent)
    );
    let colour = crate::SpawnProblem::UnknownField("colour".into());
    assert_eq!(problems[3], &unknown("PointLight", colour));
    assert!(warnings[2].to_string().contains("Hinge"));
    let light = world.get::<PointLight>(entities[0]).expect("a light");
    assert_eq!(light.intensity, 3.0, "the known field is set");
    let place = world.get::<Transform>(entities[0]).expect("a place");
    assert_eq!(place.position, Vec3::Y);
}

#[test]
fn req_scene_047_an_entity_of_an_instance_is_found_by_its_derived_id() {
    let mut world = World::new();
    let ids = Uuid::from_u128(11);
    let entity = world.spawn((Name::new("Inner"), Transform::default()));
    let mut map = EntityIdMap::new();
    let derived = crate::derived_id(ids, &[Uuid::from_u128(12)]);
    map.insert(derived, entity);
    world.insert_resource(map);
    let edit = SceneEdit {
        scene: Uuid::from_u128(1),
        changed: vec![EntityEdit {
            position: Some(Vec3::Z),
            ..EntityEdit::new(derived)
        }],
        ..SceneEdit::default()
    };
    assert_eq!(SceneSpawner::apply_edit(&mut world, &edit, None), []);
    let place = world.get::<Transform>(entity).expect("a transform");
    assert_eq!(place.position, Vec3::Z);
}
