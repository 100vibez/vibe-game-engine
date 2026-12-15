//! Tests of the scene file dialogs and of the question about unsaved changes, with no
//! window (REQ-EDITOR-033 and REQ-EDITOR-034).
//!
//! The native file dialogs are replaced by a [`Picker`] that answers with prepared paths and
//! records what it was asked.

use std::path::{Path, PathBuf};
use std::time::Instant;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_theme, EditorShell, FileRequest};

use crate::support::*;

// REQ-EDITOR-033: scenes are opened and saved with file dialogs.

#[test]
fn req_editor_033_save_scene_asks_for_a_file_only_the_first_time() {
    let dir = TempDir::new().expect("temp dir");
    let root = project(&dir, "demo", "Demo");
    let mut session = session(&dir);
    session.open_project(&root).expect("project opens");
    session.new_scene();
    session.create_entity("Cube");
    let (mut harness, picker) = shell_with_picker(session);

    let file = root.join("Content").join("Scenes").join("level.vscene");
    picker.answer(Some(&file));
    click_menu(&mut harness, "File", "Save Scene");
    assert!(file.is_file());
    assert!(!harness.state().session.is_active_scene_dirty());
    assert_eq!(
        picker.requests(),
        [FileRequest::SaveScene {
            start: Some(root.join("Content").join("Scenes")),
            file_name: "Untitled Scene.vscene".to_string(),
        }]
    );

    harness.state_mut().session.create_entity("Sphere");
    click_menu(&mut harness, "File", "Save Scene");
    assert_eq!(picker.requests().len(), 1, "the scene has a file now");
    assert!(!harness.state().session.is_active_scene_dirty());
}

#[test]
fn req_editor_033_save_as_and_open_scene_use_file_dialogs() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let (mut harness, picker) = shell_with_picker(session);

    picker.answer(None);
    click_menu(&mut harness, "File", "Save Scene As...");
    assert!(harness.state().session.is_active_scene_dirty(), "cancelled");

    let file = dir.path().join("copy.vscene");
    picker.answer(Some(&file));
    click_menu(&mut harness, "File", "Save Scene As...");
    assert!(file.is_file());
    picker.answer(None);
    click_menu(&mut harness, "File", "Save Scene As...");
    assert_eq!(
        picker.requests()[2],
        FileRequest::SaveScene {
            start: Some(dir.path().to_path_buf()),
            file_name: "copy.vscene".to_string(),
        },
        "a scene with a file starts in its folder"
    );

    click_menu(&mut harness, "File", "New Scene");
    picker.answer(Some(&file));
    click_menu(&mut harness, "File", "Open Scene...");
    let session = &harness.state().session;
    assert_eq!(
        session.scenes.len(),
        2,
        "the open file is made active again"
    );
    let active = session.scenes.active_scene().expect("a scene is active");
    assert_eq!(active.path(), Some(file.as_path()));
    assert!(matches!(
        picker.requests()[3],
        FileRequest::OpenScene { start: None }
    ));
}

// REQ-EDITOR-060: the scene files of the editor end in `.vscene`.

#[test]
fn req_editor_060_save_as_writes_under_a_name_with_the_ending() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let (mut harness, picker) = shell_with_picker(session);

    for (chosen, written) in [
        ("first.json", "first.json.vscene"),
        ("second", "second.vscene"),
        ("third.vscene", "third.vscene"),
    ] {
        picker.answer(Some(&dir.path().join(chosen)));
        click_menu(&mut harness, "File", "Save Scene As...");

        let file = dir.path().join(written);
        assert!(file.is_file(), "{written} is written");
        assert!(chosen == written || !dir.path().join(chosen).exists());
        let active = harness.state().session.scenes.active_scene();
        let active = active.expect("a scene is active");
        assert_eq!(active.path(), Some(file.as_path()));
        assert_eq!(active.display_name(), written.trim_end_matches(".vscene"));
        assert!(
            console_has(&mut harness, written),
            "the Console names {written}"
        );
    }
    assert!(matches!(
        &picker.requests()[0],
        FileRequest::SaveScene { file_name, .. } if file_name == "Untitled Scene.vscene"
    ));
}

#[test]
fn req_editor_060_a_scene_with_another_name_is_opened_and_saved_in_place() {
    let dir = TempDir::new().expect("temp dir");
    let file = dir.path().join("old_level.json");
    let mut writer = session(&dir);
    writer.new_scene();
    writer.create_entity("Cube");
    writer.save_active_scene_as(&file, Instant::now());
    let (mut harness, picker) = shell_with_picker(session(&dir));

    picker.answer(Some(&file));
    click_menu(&mut harness, "File", "Open Scene...");
    assert_eq!(harness.state().session.scenes.len(), 1);
    harness.state_mut().session.create_entity("Sphere");
    click_menu(&mut harness, "File", "Save Scene");

    assert_eq!(picker.requests().len(), 1, "Save Scene asks for no file");
    assert_eq!(saved_entity_count(&file), 2);
    assert!(!dir.path().join("old_level.vscene").exists());
    let active = harness.state().session.scenes.active_scene();
    assert_eq!(active.and_then(|scene| scene.path()), Some(file.as_path()));
}

#[test]
fn req_editor_033_cancelling_open_scene_changes_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let (mut harness, picker) = shell_with_picker(session);
    let tab = |harness: &Shell| {
        let scene = harness.state().session.scenes.active_scene();
        scene.expect("a scene is active").tab_id()
    };
    let before = tab(&harness);

    picker.answer(None);
    click_menu(&mut harness, "File", "Open Scene...");

    assert_eq!(picker.requests().len(), 1, "the file dialog was shown");
    let session = &harness.state().session;
    assert_eq!(session.scenes.len(), 1);
    assert_eq!(tab(&harness), before);
    let document = session.active_document().expect("a scene is active");
    assert_eq!(document.entities.len(), 1);
    assert!(session.is_active_scene_dirty());
}

#[test]
fn req_editor_033_without_a_scenes_folder_the_dialogs_start_in_the_content_folder() {
    let dir = TempDir::new().expect("temp dir");
    let root = project(&dir, "demo", "Demo");
    let content = root.join("Content");
    std::fs::remove_dir_all(content.join("Scenes")).expect("Scenes is removed");
    let mut session = session(&dir);
    session.open_project(&root).expect("project opens");
    session.new_scene();
    session.create_entity("Cube");
    let (mut harness, picker) = shell_with_picker(session);

    picker.answer(None);
    click_menu(&mut harness, "File", "Save Scene As...");
    picker.answer(None);
    click_menu(&mut harness, "File", "Open Scene...");

    assert_eq!(
        picker.requests(),
        [
            FileRequest::SaveScene {
                start: Some(content.clone()),
                file_name: "Untitled Scene.vscene".to_string(),
            },
            FileRequest::OpenScene {
                start: Some(content)
            },
        ]
    );
}

#[test]
fn req_editor_033_a_failed_save_is_reported_in_the_console() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let (mut harness, picker) = shell_with_picker(session);

    picker.answer(Some(&dir.path().join("missing").join("a.vscene")));
    click_menu(&mut harness, "File", "Save Scene As...");

    assert!(harness.state().session.is_active_scene_dirty());
    assert!(console_has(&mut harness, "[ERROR] Failed to save scene"));
}

#[test]
fn req_editor_033_save_entries_are_disabled_without_a_scene() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session(&dir));
    harness.get_by_label("File").click();
    harness.run();
    assert!(is_disabled(&harness, "Save Scene"));
    assert!(is_disabled(&harness, "Save Scene As..."));
    assert!(!is_disabled(&harness, "Open Scene..."));
}

// REQ-EDITOR-034: the question about unsaved changes.

/// A session with two changed scenes: "first", saved to a file and changed since, and the
/// active "Untitled Scene 2", which has no file.
fn session_with_two_changed_scenes(dir: &TempDir) -> (EditorSession, PathBuf) {
    let mut session = session(dir);
    let file = dir.path().join("first.vscene");
    session.new_scene();
    session.create_entity("Cube");
    session.save_active_scene_as(&file, Instant::now());
    session.create_entity("Sphere");
    session.new_scene();
    session.create_entity("Cone");
    (session, file)
}

fn saved_entity_count(file: &Path) -> usize {
    let text = std::fs::read_to_string(file).expect("scene file");
    let document: vibe_scene::SceneDocument = serde_json::from_str(&text).expect("scene");
    document.entities.len()
}

#[test]
fn req_editor_034_exit_asks_for_each_changed_scene_and_saves_the_one_named() {
    let dir = TempDir::new().expect("temp dir");
    let (session, file) = session_with_two_changed_scenes(&dir);
    let (mut harness, _) = shell_with_picker(session);

    click_menu(&mut harness, "File", "Exit");
    assert!(!harness.state().exit_requested());
    harness.get_by_label("Do you want to save the changes to 'first'?");
    harness.get_by_label("1 other scene has unsaved changes.");

    click(&mut harness, "Save");
    assert_eq!(
        saved_entity_count(&file),
        2,
        "the named scene, not the active one"
    );
    harness.get_by_label("Do you want to save the changes to 'Untitled Scene 2'?");
    assert!(!harness.state().exit_requested());

    click(&mut harness, "Don't Save");
    assert!(harness.state().exit_requested());
    assert!(harness.query_by_label("Unsaved Changes").is_none());
}

#[test]
fn req_editor_034_cancel_keeps_the_editor_open() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_two_changed_scenes(&dir);
    let (mut harness, _) = shell_with_picker(session);

    // The window's close button calls `request_exit`, as File > Exit does.
    harness.state_mut().request_exit();
    harness.run();
    click(&mut harness, "Cancel");
    assert!(!harness.state().exit_requested());
    assert!(harness.query_by_label("Unsaved Changes").is_none());

    harness.state_mut().request_exit();
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!harness.state().exit_requested());
    assert!(harness.query_by_label("Unsaved Changes").is_none());
}

#[test]
fn req_editor_034_a_save_that_does_not_happen_keeps_the_question() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let (mut harness, picker) = shell_with_picker(session);
    click_menu(&mut harness, "File", "Exit");

    picker.answer(None);
    click(&mut harness, "Save");
    harness.get_by_label("Do you want to save the changes to 'Untitled Scene'?");
    assert!(!harness.state().exit_requested(), "Save As was cancelled");

    picker.answer(Some(&dir.path().join("missing").join("a.vscene")));
    click(&mut harness, "Save");
    harness.get_by_label_contains("Failed to save scene");
    assert!(!harness.state().exit_requested(), "the save failed");

    let file = dir.path().join("kept.vscene");
    picker.answer(Some(&file));
    click(&mut harness, "Save");
    assert!(harness.state().exit_requested());
    assert_eq!(saved_entity_count(&file), 1);
    assert!(console_has(&mut harness, "[ERROR] Failed to save scene"));
}

#[test]
fn req_editor_034_a_blank_untitled_scene_is_not_asked_about() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    let (mut harness, _) = shell_with_picker(session);
    click_menu(&mut harness, "File", "Exit");
    assert!(harness.state().exit_requested());
}

#[test]
fn req_editor_034_an_untitled_scene_with_a_description_or_metadata_is_asked_about() {
    for kept in ["description", "metadata"] {
        let dir = TempDir::new().expect("temp dir");
        let mut session = session(&dir);
        session.new_scene();
        let document = session.active_document_mut().expect("a scene is open");
        if kept == "description" {
            document.description = Some("The first level".to_string());
        } else {
            let author = serde_json::json!("Ann");
            document.metadata.insert("author".to_string(), author);
        }
        let (mut harness, _) = shell_with_picker(session);

        click_menu(&mut harness, "File", "Exit");

        assert!(!harness.state().exit_requested(), "with a {kept}");
        harness.get_by_label("Do you want to save the changes to 'Untitled Scene'?");
    }
}

#[test]
fn req_editor_034_opening_a_project_asks_first_and_cancel_returns_to_the_browser() {
    let dir = TempDir::new().expect("temp dir");
    let epsilon = project(&dir, "epsilon", "Epsilon");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let (mut harness, picker) = shell_with_picker(session);
    click_menu(&mut harness, "File", "Open Project...");

    picker.answer(Some(&epsilon));
    click(&mut harness, "Open Other...");
    harness.get_by_label("Do you want to save the changes to 'Untitled Scene'?");
    assert!(
        harness.query_by_label("Recent Projects").is_none(),
        "hidden meanwhile"
    );
    click(&mut harness, "Cancel");
    assert_eq!(project_name(&harness), None);
    harness.get_by_label("Recent Projects");

    picker.answer(Some(&epsilon));
    click(&mut harness, "Open Other...");
    click(&mut harness, "Don't Save");
    assert_eq!(project_name(&harness).as_deref(), Some("Epsilon"));
    let session = &harness.state().session;
    assert_eq!(session.scenes.len(), 1);
    let document = session.active_document().expect("a new scene");
    let names: Vec<&str> = document.entities.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Sun", "Sky", "Camera", "Floor"], "REQ-EDITOR-097");
}

#[test]
fn req_editor_034_creating_a_project_asks_first_and_cancel_returns_to_the_form() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let (mut harness, _) = shell_with_picker(session);
    click_menu(&mut harness, "File", "New Project...");
    harness
        .get_by_label("Project name")
        .set_text_value_accesskit("Kept");
    let location = dir.path().display().to_string();
    harness
        .get_by_label("Project location")
        .set_text_value_accesskit(&location);
    harness.run();

    click(&mut harness, "Create");
    harness.get_by_label("Do you want to save the changes to 'Untitled Scene'?");
    click(&mut harness, "Cancel");
    assert!(!dir.path().join("Kept").exists(), "nothing is created");
    let name = harness.get_by_label("Project name").value();
    assert_eq!(
        name.as_deref(),
        Some("Kept"),
        "the form shows again as it was"
    );

    click(&mut harness, "Create");
    click(&mut harness, "Don't Save");
    assert_eq!(project_name(&harness).as_deref(), Some("Kept"));
}

#[test]
fn req_editor_034_the_question_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_two_changed_scenes(&dir);
    let mut shell = EditorShell::new(session);
    shell.request_exit();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(|ui, shell: &mut EditorShell| shell.ui(ui), shell);
    harness.run();
    harness.remove_cursor();
    harness.run();
    harness.snapshot("unsaved_changes");
}
