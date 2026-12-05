//! The operations of the session that the viewport uses (REQ-EDITOR-025, REQ-EDITOR-027,
//! REQ-EDITOR-028 and REQ-EDITOR-030).

use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::{EditorSession, NoticeLevel};

use super::{entity_names, id_of, session};

/// The transform of the entity called `name` in the active scene.
fn transform_of(session: &EditorSession, name: &str) -> vibe_core::Transform {
    let document = session.active_document().expect("a scene is active");
    document
        .get_entity(id_of(session, name))
        .expect("entity exists")
        .transform
}

/// `transform` moved by `offset`.
fn moved(transform: vibe_core::Transform, offset: glam::Vec3) -> vibe_core::Transform {
    vibe_core::Transform {
        position: transform.position + offset,
        ..transform
    }
}

#[test]
fn req_editor_027_a_transform_drag_is_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");
    let start = transform_of(&session, "Cube");
    session
        .scenes
        .active_scene_mut()
        .expect("scene")
        .mark_clean();

    assert!(session.begin_transform_drag(cube));
    for step in 1..=5 {
        assert!(session.drag_transform(moved(start, glam::Vec3::X * step as f32)));
    }
    assert!(
        !session.is_active_scene_dirty(),
        "nothing is recorded during the drag"
    );
    assert!(session.end_transform_drag());
    assert!(session.is_active_scene_dirty());
    let after_first = transform_of(&session, "Cube");
    assert_eq!(after_first.position, glam::Vec3::X * 5.0);

    assert!(session.begin_transform_drag(cube));
    assert!(session.drag_transform(moved(after_first, glam::Vec3::Y)));
    assert!(session.end_transform_drag());

    assert!(session.undo());
    assert_eq!(
        transform_of(&session, "Cube").position,
        after_first.position
    );
    assert!(session.undo());
    assert_eq!(transform_of(&session, "Cube").position, start.position);
    assert!(session.redo());
    assert_eq!(
        transform_of(&session, "Cube").position,
        after_first.position
    );
}

#[test]
fn req_editor_027_a_drag_with_no_change_or_no_drag_records_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");
    let start = transform_of(&session, "Cube");

    assert!(
        !session.drag_transform(moved(start, glam::Vec3::X)),
        "no drag is open"
    );
    assert!(!session.end_transform_drag());
    assert!(
        !session.begin_transform_drag(uuid::Uuid::new_v4()),
        "no such entity"
    );

    assert!(session.begin_transform_drag(cube));
    assert!(session.is_dragging_transform());
    assert!(session.drag_transform(moved(start, glam::Vec3::X)));
    assert!(session.drag_transform(start));
    assert!(
        !session.end_transform_drag(),
        "the transform is back where it was"
    );
    assert!(!session.is_dragging_transform());
    assert!(session.undo(), "the creation is the last step");
    assert!(entity_names(&session).is_empty());
}

#[test]
fn req_editor_025_no_transform_drag_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");

    assert!(session.play());
    assert!(!session.begin_transform_drag(cube));
    assert!(session.pause());
    assert!(!session.begin_transform_drag(cube));
    assert!(session.stop());
    assert!(session.begin_transform_drag(cube));
}

#[test]
fn req_editor_028_focus_needs_a_selection_and_keeps_the_view_direction() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");
    let document = session.active_document_mut().expect("scene");
    document
        .get_entity_mut(cube)
        .expect("entity")
        .transform
        .position = glam::Vec3::new(7.0, 1.0, -3.0);
    let before = session.camera.clone();

    assert!(!session.focus_on_selection(), "nothing is selected");
    assert_eq!(session.camera.position(), before.position());

    session.set_selection(vec![cube]);
    assert!(session.focus_on_selection());
    assert_eq!(session.camera.target, glam::Vec3::new(7.0, 1.0, -3.0));
    assert_eq!(
        (session.camera.yaw, session.camera.pitch),
        (before.yaw, before.pitch)
    );
    assert!(session.camera.distance >= 0.5 && session.camera.distance < before.distance);
}

#[test]
fn req_editor_030_a_model_is_added_as_one_step_but_not_during_play() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let root = dir.path().join("demo");
    std::fs::create_dir_all(&root).expect("project directory");
    ProjectState::create(&root, "Demo").expect("project is created");
    session.open_project(&root).expect("project opens");
    let model = root.join("Content").join("robot.glb");
    let model = model.as_path();
    assert!(
        !session.add_model(model, glam::Vec3::ZERO),
        "no scene is open"
    );

    session.new_scene();
    assert!(session.play());
    session.take_notices();
    assert!(!session.add_model(model, glam::Vec3::ZERO));
    let notices = session.take_notices();
    assert!(notices
        .iter()
        .any(|notice| notice.level == NoticeLevel::Warn && notice.message.contains("Play")));
    assert!(session.stop());

    assert!(session.add_model(model, glam::Vec3::new(1.0, 0.0, 2.0)));
    assert_eq!(entity_names(&session), ["robot"]);
    assert_eq!(
        transform_of(&session, "robot").position,
        glam::Vec3::new(1.0, 0.0, 2.0)
    );
    assert!(session.undo());
    assert!(entity_names(&session).is_empty());
}
