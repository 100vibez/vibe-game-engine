//! REQ-EDITOR-191: a save writes its files off the interface thread, and a save that fails
//! is a toast and leaves the file as it was.

use std::path::Path;
use std::time::Instant;

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, SaveOutcome, ToastLevel, ToastLink};
use vibe_editor::shell::EditorShell;

use crate::support::{click_menu, console_has, harness_of, project, session};

/// A session with the project `Game` open and a scene with a cube saved in it. Returns the
/// session and the file of the scene.
fn saved_scene(dir: &TempDir) -> (EditorSession, std::path::PathBuf) {
    let root = project(dir, "Game", "Game");
    let mut session = session(dir);
    session.open_project(&root).expect("project opens");
    session.new_scene();
    session.create_entity("Cube");
    let file = root.join("Content/Courtyard.vscene");
    let saved = session.save_active_scene_as(&file, Instant::now());
    assert_eq!(saved, SaveOutcome::Saved, "a quick save ends at once");
    session.take_notices();
    (session, file)
}

/// Makes `path` read-only, or writable again.
fn set_read_only(path: &Path, read_only: bool) {
    let mut permissions = std::fs::metadata(path).expect("file").permissions();
    permissions.set_readonly(read_only);
    std::fs::set_permissions(path, permissions).expect("permissions");
}

#[test]
fn req_editor_191_a_failed_save_is_a_toast_and_keeps_the_file_and_the_changes() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = saved_scene(&dir);
    let before = std::fs::read_to_string(&file).expect("scene file");
    session.create_entity("Lamp");
    set_read_only(&file, true);

    let outcome = session.save_active_scene(Instant::now());
    set_read_only(&file, false);

    assert_eq!(outcome, SaveOutcome::Failed);
    assert!(session.is_active_scene_dirty(), "the changes are kept");
    assert_eq!(std::fs::read_to_string(&file).expect("file"), before);
    let toast = &session.toasts().last().expect("a toast").toast;
    assert_eq!(toast.level, ToastLevel::Error);
    assert_eq!(toast.title, "Save failed");
    assert_eq!(toast.line, "Courtyard.vscene: The file is read-only");
    let reveal = "Failed to save scene Courtyard".to_owned();
    assert_eq!(toast.link, Some(ToastLink::Console(Some(reveal))));
    let notices = session.take_notices();
    assert_eq!(
        notices.last().map(|notice| notice.message.as_str()),
        Some("Failed to save scene Courtyard: The file is read-only")
    );
}

#[test]
fn req_editor_191_a_save_project_that_fails_names_the_file() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = saved_scene(&dir);
    session.create_entity("Lamp");
    set_read_only(&file, true);

    assert!(session.save_project());
    set_read_only(&file, false);

    assert!(session.is_active_scene_dirty());
    let toast = &session.toasts().last().expect("a toast").toast;
    assert_eq!(toast.title, "Save failed");
    assert_eq!(toast.line, "Courtyard.vscene: The file is read-only");
    let notices = session.take_notices();
    let saved = notices
        .iter()
        .any(|n| n.message.starts_with("Project 'Game' saved"));
    assert!(!saved, "a project that failed is not said to be saved");
}

#[test]
fn req_editor_191_a_save_into_a_folder_that_cannot_be_written_shows_a_toast() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = saved_scene(&dir);
    let locked = dir.path().join("locked");
    std::fs::create_dir(&locked).expect("folder");
    set_read_only(&locked, true);
    if std::fs::write(locked.join("probe"), "").is_ok() {
        // The tests run with rights that no folder refuses: nothing to check.
        set_read_only(&locked, false);
        return;
    }
    let mut harness = harness_of(EditorShell::new(session));
    let file = locked.join("Courtyard.vscene");
    let outcome = harness
        .state_mut()
        .session
        .save_active_scene_as(&file, Instant::now());
    harness.run();
    set_read_only(&locked, false);

    assert_eq!(outcome, SaveOutcome::Failed);
    assert!(!file.exists());
    harness.get_by_label("Save failed");
    harness.get_by_label("Courtyard.vscene: Access is denied");
    assert!(console_has(&mut harness, "Failed to save scene Courtyard"));
}

#[test]
fn req_editor_191_a_save_that_works_posts_no_toast() {
    let dir = TempDir::new().expect("temp dir");
    let (session, file) = saved_scene(&dir);
    let mut harness = harness_of(EditorShell::new(session));
    harness.state_mut().session.create_entity("Lamp");
    click_menu(&mut harness, "File", "Save Scene");

    assert!(!harness.state().session.is_active_scene_dirty());
    assert!(harness.state().session.toasts().is_empty());
    assert!(std::fs::read_to_string(&file)
        .expect("file")
        .contains("Lamp"));
    assert!(harness.query_by_label("Save failed").is_none());
}
