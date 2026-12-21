//! REQ-EDITOR-285, criteria 6, 7 and 9: a save, a closing and an exit remove the copies of
//! their scenes, also of a round that ends later; a hidden file left by a crash is never
//! offered.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_editor::session::{autosave_path, autosave_writing_path, EditorSession};
use vibe_editor::shell::EditorShell;

use crate::support::{click, harness_of, project, session};

use super::{
    add_scene, assert_quiet_and_clean, autosave_on, changed_scene, read, start_round, TestDisk,
};

/// A session with the project `Game` open, autosave on, and a changed scene saved in it
/// for each of `names`. Gives the session, the folder of the project and the files.
fn project_scenes(dir: &TempDir, names: &[&str]) -> (EditorSession, PathBuf, Vec<PathBuf>) {
    let root = project(dir, "Game", "Game");
    let mut session = session(dir);
    session.open_project(&root).expect("project opens");
    autosave_on(&mut session);
    let content = root.join("Content");
    let files = names
        .iter()
        .map(|name| add_scene(&mut session, &content, name))
        .collect();
    session.take_notices();
    (session, root, files)
}

/// Starts a round that is held, runs `meanwhile` during the hold, then lets the round end.
fn during_a_held_round(session: &mut EditorSession, meanwhile: impl FnOnce(&mut EditorSession)) {
    let disk = TestDisk::held();
    start_round(session, &disk, Instant::now());
    disk.wait_for_a_write();
    meanwhile(session);
    disk.release();
    session.wait_for_autosave();
}

/// Makes `path` read-only, or writable again.
fn set_read_only(path: &Path, read_only: bool) {
    let mut permissions = std::fs::metadata(path).expect("file").permissions();
    permissions.set_readonly(read_only);
    std::fs::set_permissions(path, permissions).expect("permissions");
}

#[test]
fn req_editor_285_save_as_during_a_round_leaves_no_copy_at_either_path() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    let other = dir.path().join("Hall.vscene");
    during_a_held_round(&mut session, |session| {
        session.save_active_scene_as(&other, Instant::now());
    });
    assert!(!autosave_path(&file).exists(), "the old path");
    assert!(!autosave_path(&other).exists(), "the new path");
    assert_quiet_and_clean(&session, &file);
}

#[test]
fn req_editor_285_save_project_during_a_round_removes_the_copies_it_saved() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, _, files) = project_scenes(&dir, &["Room", "Hall"]);
    during_a_held_round(&mut session, |session| {
        assert!(session.save_project());
    });
    for file in &files {
        assert!(!autosave_path(file).exists(), "{}", file.display());
        assert_quiet_and_clean(&session, file);
    }
}

#[test]
fn req_editor_285_a_scene_whose_save_failed_keeps_its_copy() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, _, files) = project_scenes(&dir, &["Room", "Hall"]);
    let (failing, saved) = (&files[0], &files[1]);
    set_read_only(failing, true);
    during_a_held_round(&mut session, |session| {
        assert!(session.save_project());
    });
    set_read_only(failing, false);
    assert!(
        read(&autosave_path(failing)).contains("Cone"),
        "the failed one"
    );
    assert!(!autosave_path(saved).exists(), "the saved one");
    let unsaved = session.unsaved_scenes();
    let names: Vec<&str> = unsaved.iter().map(|scene| scene.name.as_str()).collect();
    assert_eq!(names, ["Room"], "the failed one keeps its changes");
}

#[test]
fn req_editor_285_closing_a_scene_during_a_round_leaves_no_copy() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    during_a_held_round(&mut session, |session| {
        let tab_id = session.scenes.active_scene().expect("scene").tab_id();
        assert!(session.close_scene(tab_id));
    });
    assert!(!autosave_path(&file).exists());
}

#[test]
fn req_editor_285_another_project_during_a_round_leaves_no_copy() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, _, files) = project_scenes(&dir, &["Room"]);
    let other = project(&dir, "Other", "Other");
    during_a_held_round(&mut session, |session| {
        session.switch_project(&other).expect("project opens");
        while session.opening_project() {
            std::thread::sleep(Duration::from_millis(10));
            session.update_background_work();
        }
    });
    assert!(!autosave_path(&files[0]).exists());
}

#[test]
fn req_editor_285_a_project_that_fails_to_open_removes_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    during_a_held_round(&mut session, |session| {
        let missing = dir.path().join("Nowhere");
        assert!(session.switch_project(&missing).is_err());
    });
    assert!(autosave_path(&file).is_file(), "nothing was closed");
    assert_eq!(session.scenes.len(), 1);
}

#[test]
fn req_editor_285_a_confirmed_exit_during_a_round_leaves_no_copy() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    during_a_held_round(&mut session, EditorSession::remove_autosaves);
    assert!(!autosave_path(&file).exists());
}

#[test]
fn req_editor_285_a_cancelled_exit_removes_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    during_a_held_round(&mut session, |_| {});
    assert!(autosave_path(&file).is_file());
    let mut harness = harness_of(EditorShell::new(session));
    harness.state_mut().request_exit();
    harness.run();
    assert!(harness.query_by_label("Cancel").is_some(), "the question");
    click(&mut harness, "Cancel");
    assert!(!harness.state().exit_requested());
    assert!(autosave_path(&file).is_file());
}

#[test]
fn req_editor_285_a_hidden_file_left_by_a_crash_is_never_offered() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    // A crash after a rename left a new copy, and one during a write a hidden file.
    let copy = autosave_path(&file);
    let hidden = autosave_writing_path(&copy);
    during_a_held_round(&mut session, |_| {});
    std::fs::write(&hidden, "{ cut").expect("hidden file");
    drop(session);

    let mut reopened = session_of(&dir);
    assert!(reopened.open_scene(&file));
    let offer = reopened.recoverable_scene().expect("the copy is offered");
    assert!(reopened.recover_autosave(offer.tab_id));
    let names = entity_names(&reopened);
    assert!(names.iter().any(|name| name == "Cone"), "the renamed copy");

    reopened.create_entity("Torus");
    let start = Instant::now();
    assert!(!reopened.autosave_if_due(start), "the interval starts");
    start_round(&mut reopened, &TestDisk::failing(false, false), start);
    reopened.wait_for_autosave();
    assert!(!hidden.exists(), "gone once the copy is written again");

    std::fs::write(&hidden, "{ cut").expect("hidden file");
    reopened.save_active_scene(Instant::now());
    assert!(
        !copy.exists() && !hidden.exists(),
        "and once a save removes the copy"
    );
}

/// A new session on `dir`, with autosave on.
fn session_of(dir: &TempDir) -> EditorSession {
    let mut session = session(dir);
    autosave_on(&mut session);
    session
}

/// The names of the entities of the active scene.
fn entity_names(session: &EditorSession) -> Vec<String> {
    let document = session.active_document().expect("a scene is active");
    let entities = document.entities.iter();
    entities.map(|entity| entity.name.clone()).collect()
}
