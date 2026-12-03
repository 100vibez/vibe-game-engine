//! Tests that the active scene stays the same in play mode (REQ-EDITOR-044).

use std::time::Instant;

use tempfile::TempDir;
use vibe_editor::project::{ProjectError, ProjectState};
use vibe_editor::session::{EditorSession, NoticeLevel};

fn session(dir: &TempDir) -> EditorSession {
    EditorSession::with_preferences_path(dir.path().join("config").join("preferences.json"))
}

fn entity_names(session: &EditorSession) -> Vec<String> {
    let document = session.active_document().expect("a scene is active");
    let entities = document.entities.iter();
    entities.map(|entity| entity.name.clone()).collect()
}

/// Whether the session's new notices hold a warning that mentions Play.
fn warned(session: &mut EditorSession) -> bool {
    let notices = session.take_notices();
    notices
        .iter()
        .any(|notice| notice.level == NoticeLevel::Warn && notice.message.contains("Play"))
}

#[test]
fn req_editor_044_no_scene_is_created_or_opened_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Saved");
    let file = dir.path().join("saved.scene.json");
    session.save_active_scene_as(&file, Instant::now());
    session.new_scene();
    session.create_entity("Cube");

    for pause in [false, true] {
        assert!(session.play());
        if pause {
            assert!(session.pause());
        }
        session.take_notices();
        session.new_scene();
        assert!(warned(&mut session));
        assert!(!session.open_scene(&file), "it is open, but not active");
        assert!(warned(&mut session));
        assert_eq!(session.scenes.len(), 2);
        assert_eq!(session.scenes.active_index(), Some(1));
        assert!(session.stop());
    }
    assert_eq!(entity_names(&session), ["Cube"]);

    assert!(session.open_scene(&file));
    assert_eq!(entity_names(&session), ["Saved"]);
}

#[test]
fn req_editor_044_stop_restores_the_scene_that_play_started_in() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("First");
    session.new_scene();
    session.create_entity("Cube");

    assert!(session.play());
    let document = session.active_document_mut().expect("scene");
    document.entities[0].name = "Changed by play".to_string();
    session.new_scene();
    assert!(session.stop());
    assert_eq!(entity_names(&session), ["Cube"]);
    let first = session.scenes.get(0).expect("scene").tab_id();
    assert!(session.activate_scene(first));
    assert_eq!(entity_names(&session), ["First"]);
}

#[test]
fn req_editor_044_no_project_is_opened_or_created_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("demo");
    ProjectState::create(&root, "Demo").expect("project is created");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    assert!(session.play());
    session.take_notices();

    let refused =
        |result: Result<(), ProjectError>| matches!(result, Err(ProjectError::InPlayMode));
    assert!(refused(session.open_project(&root)));
    assert!(warned(&mut session));
    assert!(refused(session.switch_project(&root)));
    assert!(warned(&mut session));
    assert!(refused(
        session.create_project(dir.path(), "Game").map(|_| ())
    ));
    assert!(warned(&mut session));
    assert!(session.project.is_none());
    assert!(!dir.path().join("Game").exists());
    assert_eq!(entity_names(&session), ["Cube"]);

    assert!(session.stop());
    session.switch_project(&root).expect("project opens");
    assert_eq!(
        session.project.as_ref().map(ProjectState::name),
        Some("Demo")
    );
}
