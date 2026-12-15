//! REQ-EDITOR-266: Redo of a step that created entities brings back the same entities, with
//! the same ids, so that the steps after it act on them.

use glam::Vec3;
use tempfile::TempDir;
use uuid::Uuid;
use vibe_core::Transform;
use vibe_editor::project::ProjectState;
use vibe_editor::session::{EditorSession, NewEntity};

use super::session;

/// The ids of the entities of the active scene, in their order.
fn ids(session: &EditorSession) -> Vec<Uuid> {
    let document = session.active_document().expect("a scene is active");
    document.entities.iter().map(|entity| entity.id).collect()
}

/// The id of the last entity of the active scene: the one that was just added.
fn last(session: &EditorSession) -> Uuid {
    *ids(session).last().expect("an entity")
}

/// Undoes `steps` steps and redoes them, and gives the ids of the scene after.
fn undo_and_redo(session: &mut EditorSession, steps: usize) -> Vec<Uuid> {
    for _ in 0..steps {
        assert!(session.undo());
    }
    for _ in 0..steps {
        assert!(session.redo());
    }
    ids(session)
}

#[test]
fn req_editor_266_a_change_after_a_creation_is_redone_on_the_same_entity() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    assert!(session.create_entity("Empty"));
    let created = last(&session);
    let moved = Transform::from_xyz(1.0, 2.0, 3.0);
    assert!(session.set_entity_transform(created, moved, None));

    assert_eq!(undo_and_redo(&mut session, 2), [created]);

    let document = session.active_document().expect("a scene");
    let entity = document.get_entity(created).expect("the same entity");
    assert_eq!(entity.transform.position, Vec3::new(1.0, 2.0, 3.0));
    assert!(!session.can_redo(), "every step was redone");
}

#[test]
fn req_editor_266_redo_of_a_create_menu_shape_gives_the_same_entity() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    assert!(session.create(NewEntity::Cube));
    let before = session.active_document().expect("a scene").entities[0].clone();

    assert_eq!(undo_and_redo(&mut session, 1), [before.id]);
    let after = &session.active_document().expect("a scene").entities[0];
    assert_eq!(after.components, before.components);
}

#[test]
fn req_editor_266_redo_of_a_dropped_model_gives_the_same_entity() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("demo");
    std::fs::create_dir_all(&root).expect("project directory");
    ProjectState::create(&root, "Demo").expect("project is created");
    let mut session = EditorSession::with_preferences_path(root.join("preferences.json"));
    session.open_project(&root).expect("project opens");
    session.new_scene();
    let model = root.join("Content").join("Models").join("robot.glb");
    assert!(session.add_model(&model, Vec3::new(1.0, 0.0, 2.0)));
    let dropped = last(&session);
    let renamed = session.rename_entity(dropped, "robot".to_string(), "Robot".to_string());
    assert!(renamed);

    assert_eq!(undo_and_redo(&mut session, 2), [dropped]);
    let document = session.active_document().expect("a scene");
    let entity = document.get_entity(dropped).expect("the same entity");
    assert_eq!(entity.name, "Robot");
}

#[test]
fn req_editor_266_redo_of_a_duplicate_gives_the_same_entities() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    assert!(session.create_entity("Crate"));
    session.set_selection(vec![last(&session)]);
    assert_eq!(session.duplicate_selected(), 1);
    let copy = last(&session);
    assert!(session.rename_entity(copy, "Crate (Copy)".to_string(), "Box".to_string()));
    let after = ids(&session);

    assert_eq!(undo_and_redo(&mut session, 3), after);
    let document = session.active_document().expect("a scene");
    assert_eq!(
        document.get_entity(copy).map(|e| e.name.as_str()),
        Some("Box")
    );
}
