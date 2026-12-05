//! The operations of the session that the Inspector uses (REQ-EDITOR-012 to
//! REQ-EDITOR-014).

use tempfile::TempDir;
use vibe_editor::session::EditorSession;

use super::{id_of, session};

/// A session with one scene and one entity, "Cube", that has a component "Light".
fn session_with_cube(dir: &TempDir) -> (EditorSession, uuid::Uuid) {
    let mut session = session(dir);
    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");
    let light = vibe_scene::ComponentData(serde_json::json!({ "intensity": 1.0, "kind": "point" }));
    session
        .active_document_mut()
        .and_then(|document| document.get_entity_mut(cube))
        .expect("Cube exists")
        .components
        .insert("Light".to_string(), light);
    (session, cube)
}

fn cube(session: &EditorSession) -> &vibe_scene::EntityData {
    let document = session.active_document().expect("a scene is active");
    document
        .get_entity(id_of(session, "Cube"))
        .expect("Cube exists")
}

#[test]
fn req_editor_012_the_enabled_flag_is_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, id) = session_with_cube(&dir);
    assert!(!session.set_entity_enabled(id, true), "already enabled");

    assert!(session.set_entity_enabled(id, false));
    assert!(!cube(&session).enabled);
    assert!(session.undo());
    assert!(cube(&session).enabled);
    assert!(!session.set_entity_enabled(uuid::Uuid::new_v4(), false));
}

#[test]
fn req_editor_013_changes_of_one_drag_are_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, id) = session_with_cube(&dir);
    let at = |x: f32| {
        let mut transform = vibe_core::Transform::default();
        transform.position.x = x;
        transform
    };
    let (first_drag, second_drag) = (Some(uuid::Uuid::new_v4()), Some(uuid::Uuid::new_v4()));

    assert!(session.set_entity_transform(id, at(1.0), first_drag));
    assert!(session.set_entity_transform(id, at(2.0), first_drag));
    assert!(session.set_entity_transform(id, at(3.0), second_drag));
    assert!(session.set_entity_transform(id, at(4.0), None));
    assert!(session.set_entity_transform(id, at(5.0), None));
    assert!(
        !session.set_entity_transform(id, at(5.0), None),
        "no change"
    );

    for expected in [4.0, 3.0, 2.0, 0.0] {
        assert!(session.undo());
        assert_eq!(cube(&session).transform.position.x, expected);
    }
    assert!(session.redo());
    assert_eq!(cube(&session).transform.position.x, 2.0);
}

#[test]
fn req_editor_014_set_component_changes_that_component_only() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, id) = session_with_cube(&dir);
    let new_light =
        vibe_scene::ComponentData(serde_json::json!({ "intensity": 2.0, "kind": "point" }));
    assert!(!session.set_component(id, "Camera", new_light.clone(), None));

    assert!(session.set_component(id, "Light", new_light, None));
    assert_eq!(cube(&session).components["Light"].0["intensity"], 2.0);
    assert_eq!(cube(&session).components.len(), 1);
    assert!(session.undo());
    assert_eq!(cube(&session).components["Light"].0["intensity"], 1.0);
}
