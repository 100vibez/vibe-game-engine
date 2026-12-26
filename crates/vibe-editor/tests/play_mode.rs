//! Tests of what the editor refuses in play mode and of what Stop restores (REQ-EDITOR-044
//! and REQ-EDITOR-045), and of when autosave saves (REQ-EDITOR-046).

use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::project::{ProjectError, ProjectState};
use vibe_editor::session::{autosave_path, EditorSession, NoticeLevel};
use vibe_editor::shell::{install_theme, EditorShell};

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
    let file = dir.path().join("saved.vscene");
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

// REQ-EDITOR-045: the scene cannot be changed in play mode, and Stop leaves it as it was.

/// A session with one scene that holds Cube and Sphere; Cube is selected.
fn session_with_entities(dir: &TempDir) -> EditorSession {
    let mut session = session(dir);
    session.new_scene();
    session.create_entity("Cube");
    session.create_entity("Sphere");
    let cube = session.active_document().expect("scene").entities[0].id;
    session.set_selection(vec![cube]);
    session
}

#[test]
fn req_editor_045_no_change_of_the_scene_is_made_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_with_entities(&dir);
    let cube = session.selection()[0];
    assert_eq!(session.copy_selected(), 1);
    assert!(session.play());
    session.take_notices();

    assert!(!session.create_entity("Cone"));
    assert!(warned(&mut session));
    assert!(!session.rename_entity(cube, "Cube".to_string(), "Box".to_string()));
    assert_eq!(session.delete_selected(), 0);
    assert_eq!(session.paste(), 0);
    assert_eq!(session.duplicate_selected(), 0);
    assert!(!session.set_entity_enabled(cube, false));
    assert!(!session.undo());
    assert!(warned(&mut session));
    assert!(!session.redo());
    assert_eq!(entity_names(&session), ["Cube", "Sphere"]);
    assert_eq!(session.selection(), [cube], "the selection is kept");

    assert!(session.stop());
    assert!(session.create_entity("Cone"));
    assert_eq!(entity_names(&session), ["Cube", "Sphere", "Cone"]);
}

#[test]
fn req_editor_045_stop_keeps_the_unsaved_state_and_the_undo_history() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_with_entities(&dir);
    assert!(session.is_active_scene_dirty());
    assert!(session.play());
    assert!(session.stop());
    assert!(
        session.is_active_scene_dirty(),
        "the changes made before Play are still unsaved"
    );
    assert_eq!(session.unsaved_scenes().len(), 1);

    let file = dir.path().join("level.vscene");
    session.save_active_scene_as(&file, Instant::now());
    assert!(session.play());
    assert!(session.pause());
    assert!(session.stop());
    assert!(
        !session.is_active_scene_dirty(),
        "a saved scene stays saved"
    );

    assert!(session.undo(), "the last step before Play");
    assert_eq!(entity_names(&session), ["Cube"]);
    assert!(session.redo());
    assert_eq!(entity_names(&session), ["Cube", "Sphere"]);
}

#[test]
fn req_editor_045_the_interface_shows_what_is_refused() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_with_entities(&dir);
    session.copy_selected();
    assert!(session.play());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    let is_disabled = |harness: &Harness<'static, EditorShell>, label: &str| {
        harness.get_by_label(label).accesskit_node().is_disabled()
    };

    assert!(is_disabled(&harness, "Enabled"), "a field of the Inspector");
    harness.get_by_label("Edit").click();
    harness.run();
    for item in ["Undo", "Paste", "Duplicate", "Delete"] {
        assert!(is_disabled(&harness, item), "{item}");
    }
    assert!(!is_disabled(&harness, "Copy"));
    assert!(!is_disabled(&harness, "Select All"));

    harness.key_press(egui::Key::Delete);
    harness.run();
    assert_eq!(entity_names(&harness.state().session).len(), 2);
}

#[test]
fn req_editor_045_redo_and_create_empty_are_disabled_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_with_entities(&dir);
    assert!(session.undo(), "Sphere can be created again");
    assert!(session.play());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    let is_disabled = |harness: &Harness<'static, EditorShell>, label: &str| {
        harness.get_by_label(label).accesskit_node().is_disabled()
    };

    harness.get_by_label("Edit").click();
    harness.run();
    assert!(is_disabled(&harness, "Redo"));
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.get_by_label("Entity").click();
    harness.run();
    assert!(is_disabled(&harness, "Create Empty"));
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Y);
    harness.run();
    assert_eq!(entity_names(&harness.state().session), ["Cube"], "no Redo");

    assert!(harness.state_mut().session.stop());
    harness.run();
    harness.get_by_label("Edit").click();
    harness.run();
    assert!(
        !is_disabled(&harness, "Redo Create entity 'Sphere'"),
        "editing again"
    );
}

// REQ-EDITOR-046: autosave waits for its interval.

#[test]
fn req_editor_046_autosave_waits_a_whole_interval_and_not_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_with_entities(&dir);
    session.preferences.auto_save = true;
    session.preferences.auto_save_interval_secs = 300;
    let file = dir.path().join("level.vscene");
    let start = Instant::now();
    let after = |seconds: u64| start + Duration::from_secs(seconds);

    assert!(!session.autosave_if_due(start), "the scene has no file");
    session.save_active_scene_as(&file, start);
    let saved = std::fs::read_to_string(&file).expect("scene file");
    session.create_entity("Cone");
    assert!(!session.autosave_if_due(after(1)));
    assert!(!session.autosave_if_due(after(299)));
    assert_eq!(std::fs::read_to_string(&file).expect("scene file"), saved);

    assert!(session.play());
    assert!(!session.autosave_if_due(after(400)), "not in play mode");
    assert!(session.stop());
    assert!(session.autosave_if_due(after(400)));
    session.wait_for_autosave();
    assert!(
        session.is_active_scene_dirty(),
        "the scene itself is not saved"
    );
    assert_eq!(std::fs::read_to_string(&file).expect("scene file"), saved);
    let copy = std::fs::read_to_string(autosave_path(&file)).expect("the autosaved copy");
    assert!(copy.contains("Cone"));

    session.create_entity("Torus");
    assert!(!session.autosave_if_due(after(699)));
    assert!(session.autosave_if_due(after(700)));
    session.wait_for_autosave();
}

#[test]
fn req_editor_046_the_first_change_is_not_saved_at_once() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_with_entities(&dir);
    let file = dir.path().join("level.vscene");
    session.save_active_scene_as(&file, Instant::now());

    let mut reopened = EditorSession::with_preferences_path(dir.path().join("other.json"));
    reopened.preferences.auto_save = true;
    reopened.preferences.auto_save_interval_secs = 300;
    assert!(reopened.open_scene(&file));
    reopened.create_entity("Cone");
    let start = Instant::now();
    assert!(
        !reopened.autosave_if_due(start),
        "nothing was saved in this run yet: the interval starts now"
    );
    assert!(!reopened.autosave_if_due(start + Duration::from_secs(299)));
    assert!(reopened.autosave_if_due(start + Duration::from_secs(300)));
    reopened.wait_for_autosave();
    assert!(!reopened.autosave_if_due(start + Duration::from_secs(301)));

    reopened.preferences.auto_save = false;
    reopened.create_entity("Torus");
    assert!(!reopened.autosave_if_due(start + Duration::from_mins(150)));
}

#[test]
fn req_editor_046_each_copy_is_reported_and_a_failed_one_is_an_error() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.preferences.auto_save = true;
    session.preferences.auto_save_interval_secs = 300;
    let start = Instant::now();
    for name in ["first", "second", "blocked"] {
        session.new_scene();
        session.save_active_scene_as(&dir.path().join(format!("{name}.vscene")), start);
        session.create_entity("Cube");
    }
    // A folder where the copy of the third scene would be written.
    std::fs::create_dir(autosave_path(&dir.path().join("blocked.vscene"))).expect("folder");
    session.take_notices();

    assert!(!session.autosave_if_due(start), "the interval starts");
    assert!(session.autosave_if_due(start + Duration::from_secs(300)));
    session.wait_for_autosave();
    let notices = session.take_notices();
    let (errors, messages): (Vec<_>, Vec<_>) = notices
        .iter()
        .partition(|notice| notice.level == NoticeLevel::Error);
    let messages: Vec<&str> = messages.iter().map(|n| n.message.as_str()).collect();
    assert_eq!(messages.len(), 2, "{messages:?}");
    for name in ["first", "second"] {
        let copy = autosave_path(&dir.path().join(format!("{name}.vscene")));
        let expected = format!("Autosaved a copy of {name}: {}", copy.display());
        assert!(messages.contains(&expected.as_str()), "{messages:?}");
    }
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.starts_with("Autosave of blocked failed"));
}
