//! REQ-EDITOR-265: Copy, Paste and Duplicate take an entity with everything under it, and
//! place only the copied roots.

use glam::{Mat4, Quat, Vec3};
use tempfile::TempDir;
use uuid::Uuid;
use vibe_core::Transform;
use vibe_editor::session::EditorSession;
use vibe_scene::{
    derived_id, ComponentData, EntityData, OverrideData, SceneDocument, SceneSources,
};

use super::{entity_names, session};

/// The ids of a lamp under a group of lights: the group, the lamp and its three parts.
struct Lamp {
    lighting: Uuid,
    lamp: Uuid,
    parts: [Uuid; 3],
}

/// A session with a scene that holds a table lamp, as the demo's room has one: a group
/// "Lighting", moved and turned, and under it "TableLamp" with a model, a flame and a light.
fn session_with_lamp(dir: &TempDir) -> (EditorSession, Lamp) {
    let mut session = session(dir);
    session.new_scene();
    let mut lighting = EntityData::new("Lighting");
    lighting.transform = Transform::from_xyz(1.0, 0.0, -2.0)
        .with_rotation(Quat::from_rotation_y(0.5))
        .with_scale(Vec3::splat(2.0));
    let mut lamp = EntityData::new("TableLamp").with_parent(lighting.id);
    lamp.transform = Transform::from_xyz(-2.4, 1.18, 4.62);
    let model = part("TableLampModel", lamp.id, Transform::IDENTITY, "Mesh");
    let flame = Transform::from_xyz(0.0, 0.5, 0.0).with_scale(Vec3::new(0.025, 0.05, 0.025));
    let flame = part("TableLampFlame", lamp.id, flame, "Material");
    let light = part(
        "TableLampLight",
        lamp.id,
        Transform::from_xyz(0.0, 0.55, 0.0),
        "PointLight",
    );
    let ids = Lamp {
        lighting: lighting.id,
        lamp: lamp.id,
        parts: [model.id, flame.id, light.id],
    };
    let document = session.active_document_mut().expect("a scene");
    document.entities = vec![lighting, lamp, model, flame, light];
    (session, ids)
}

/// A part of the lamp: an entity under it with a transform and a component.
fn part(name: &str, lamp: Uuid, transform: Transform, component: &str) -> EntityData {
    let mut part = EntityData::new(name).with_parent(lamp);
    part.transform = transform;
    let data = ComponentData(serde_json::json!({ "name": name }));
    part.components.insert(component.to_string(), data);
    part
}

fn document(session: &EditorSession) -> &SceneDocument {
    session.active_document().expect("a scene")
}

fn entity(session: &EditorSession, id: Uuid) -> &EntityData {
    document(session).get_entity(id).expect("the entity")
}

/// The entity named `name` under `parent`.
fn child_named(session: &EditorSession, parent: Uuid, name: &str) -> EntityData {
    let found = document(session)
        .children_of(parent)
        .find(|e| e.name == name);
    found.expect("the child").clone()
}

/// The world matrix of `id`: its transform and those of its ancestors.
fn world(document: &SceneDocument, id: Uuid) -> Mat4 {
    let entity = document.get_entity(id).expect("the entity");
    let local = entity.transform.to_matrix();
    match entity.parent {
        Some(parent) => world(document, parent) * local,
        None => local,
    }
}

fn assert_same_transform(copy: &EntityData, original: &EntityData) {
    let (a, b) = (copy.transform, original.transform);
    assert_eq!(a.position, b.position, "{}", original.name);
    assert_eq!(a.rotation, b.rotation, "{}", original.name);
    assert_eq!(a.scale, b.scale, "{}", original.name);
}

/// The copy of the lamp's root, which a paste or a duplicate selected alone.
fn selected_copy(session: &EditorSession) -> Uuid {
    match session.selection() {
        [copy] => *copy,
        other => panic!("one copied root is selected, not {other:?}"),
    }
}

#[test]
fn req_editor_265_duplicating_a_lamp_copies_its_parts_with_their_transforms() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, ids) = session_with_lamp(&dir);
    session.set_selection(vec![ids.lamp]);

    assert_eq!(
        session.duplicate_selected(),
        4,
        "the lamp and its three parts"
    );

    let copy = selected_copy(&session);
    let (copy, lamp) = (entity(&session, copy).clone(), entity(&session, ids.lamp));
    assert_ne!(copy.id, lamp.id);
    assert_eq!(copy.name, "TableLamp (Copy)");
    assert_eq!(copy.parent, Some(ids.lighting), "beside the original");
    assert_same_transform(&copy, lamp);
    for part in ids.parts {
        let original = entity(&session, part).clone();
        let copied = child_named(&session, copy.id, &original.name);
        assert_ne!(copied.id, original.id);
        assert_same_transform(&copied, &original);
        assert_eq!(copied.components, original.components);
        assert_eq!(entity(&session, part).parent, Some(ids.lamp), "untouched");
    }
}

#[test]
fn req_editor_265_a_pasted_subtree_keeps_its_shape() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, ids) = session_with_lamp(&dir);
    session.set_selection(vec![ids.lamp]);
    assert_eq!(session.copy_selected(), 4);
    let before = document(&session).clone();

    session.new_scene();
    assert_eq!(session.paste(), 4);

    // The scene has no "Lighting": the copy is a root, where the lamp was in the world.
    let copy = selected_copy(&session);
    assert_eq!(entity(&session, copy).parent, None);
    let at = |document: &SceneDocument, id| world(document, id).to_scale_rotation_translation();
    let (scale, rotation, position) = at(document(&session), copy);
    let (lamp_scale, lamp_rotation, lamp_position) = at(&before, ids.lamp);
    assert!(position.abs_diff_eq(lamp_position, 1e-5));
    assert!(rotation.abs_diff_eq(lamp_rotation, 1e-5));
    assert!(scale.abs_diff_eq(lamp_scale, 1e-5));
    for part in ids.parts {
        let original = before.get_entity(part).expect("the part");
        let copied = child_named(&session, copy, &original.name);
        assert_same_transform(&copied, original);
        let (a, b) = (world(document(&session), copied.id), world(&before, part));
        assert!(a.abs_diff_eq(b, 1e-4), "{} stays in place", original.name);
    }
}

#[test]
fn req_editor_265_a_parent_and_its_child_selected_are_copied_once() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, ids) = session_with_lamp(&dir);
    let light = ids.parts[2];
    session.set_selection(vec![light, ids.lamp]);

    assert_eq!(
        session.copy_selected(),
        4,
        "the light comes once, with the lamp"
    );
    assert_eq!(session.paste(), 4);

    let copy = selected_copy(&session);
    assert_eq!(entity(&session, copy).name, "TableLamp (Copy)");
    let names = entity_names(&session);
    assert_eq!(names.iter().filter(|n| *n == "TableLampLight").count(), 2);
    assert_eq!(names.len(), 9);
}

#[test]
fn req_editor_265_one_undo_removes_the_whole_copy() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, ids) = session_with_lamp(&dir);
    let before = entity_names(&session);
    session.set_selection(vec![ids.lamp]);
    assert_eq!(session.duplicate_selected(), 4);
    let after: Vec<Uuid> = document(&session).entities.iter().map(|e| e.id).collect();

    assert!(session.undo());
    assert_eq!(entity_names(&session), before);
    assert!(session.redo());
    let again: Vec<Uuid> = document(&session).entities.iter().map(|e| e.id).collect();
    assert_eq!(again, after, "Redo brings back the same entities");
}

#[test]
fn req_editor_265_a_copied_instance_stays_an_instance_of_the_same_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    let trunk = Uuid::new_v4();
    let change = OverrideData {
        entity: vec![trunk],
        name: Some("Oak".to_string()),
        ..OverrideData::default()
    };
    let tree = EntityData::new("Tree")
        .with_instance("Tree.vscene")
        .with_override(change);
    let sign = EntityData::new("Sign").with_parent(tree.id);
    let tree_id = tree.id;
    session.active_document_mut().expect("a scene").entities = vec![tree, sign];
    session.set_selection(vec![tree_id]);

    assert_eq!(session.duplicate_selected(), 2, "the tree and its sign");

    let copy = entity(&session, selected_copy(&session)).clone();
    assert_eq!(copy.instance, entity(&session, tree_id).instance);
    assert_eq!(child_named(&session, copy.id, "Sign").name, "Sign");
    let sources = SceneSources::new(move |_| {
        let mut scene = SceneDocument::new("Tree");
        scene.entities = vec![EntityData::with_id(trunk, "Trunk")];
        Ok(scene)
    });
    let spawned = document(&session).without_instances(&sources);
    let spawned = spawned.expect("the instances put in");
    let part = spawned.get_entity(derived_id(copy.id, &[trunk]));
    let part = part.expect("the copy's trunk comes from the instance");
    assert_eq!((part.name.as_str(), part.parent), ("Oak", Some(copy.id)));
}
