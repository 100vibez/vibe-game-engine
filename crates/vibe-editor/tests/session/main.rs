//! REQ-EDITOR-001: the editor's state and operations run with no window and no GPU device.
//!
//! Every test here creates an [`EditorSession`] and drives it directly. Nothing in this file
//! creates a window, an event loop or a wgpu device.

mod activation;
mod copy_subtree;
mod inspector;
mod projects;
mod redo_ids;
mod start_scene;
mod viewport;

use std::path::Path;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::{EditorSession, NoticeLevel, PlayState, SaveOutcome};

/// A session whose preferences live in a temporary directory.
fn session(dir: &TempDir) -> EditorSession {
    EditorSession::with_preferences_path(dir.path().join("config").join("preferences.json"))
}

fn entity_names(session: &EditorSession) -> Vec<String> {
    session
        .active_document()
        .expect("a scene is active")
        .entities
        .iter()
        .map(|entity| entity.name.clone())
        .collect()
}

fn id_of(session: &EditorSession, name: &str) -> uuid::Uuid {
    session
        .active_document()
        .expect("a scene is active")
        .entities
        .iter()
        .find(|entity| entity.name == name)
        .expect("entity exists")
        .id
}

#[test]
fn req_editor_001_create_select_delete_and_undo() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    assert!(!session.create_entity("Orphan"), "no scene is open yet");

    session.new_scene();
    assert!(session.create_entity("Cube"));
    assert!(session.create_entity("Sphere"));
    assert!(session.is_active_scene_dirty());

    session.set_selection(vec![id_of(&session, "Sphere")]);
    assert_eq!(session.delete_selected(), 1);
    assert_eq!(entity_names(&session), ["Cube"]);
    assert!(session.selection().is_empty());

    assert!(session.undo());
    assert_eq!(entity_names(&session), ["Cube", "Sphere"]);
    assert!(session.can_redo());
    assert!(session.redo());
    assert_eq!(entity_names(&session), ["Cube"]);
}

#[test]
fn req_editor_001_rename_can_be_undone() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let id = id_of(&session, "Cube");

    assert!(session.rename_entity(id, "Cube".to_string(), "Crate".to_string()));
    assert_eq!(entity_names(&session), ["Crate"]);
    assert!(!session.rename_entity(id, "Crate".to_string(), "Crate".to_string()));

    assert!(session.undo());
    assert_eq!(entity_names(&session), ["Cube"]);
}

#[test]
fn req_editor_001_copy_and_paste_select_the_copy() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    assert_eq!(session.paste(), 0, "the clipboard starts empty");

    session.create_entity("Cube");
    let original = id_of(&session, "Cube");
    session.set_selection(vec![original]);
    assert_eq!(session.copy_selected(), 1);
    assert_eq!(session.paste(), 1);

    assert_eq!(entity_names(&session), ["Cube", "Cube (Copy)"]);
    let copy = id_of(&session, "Cube (Copy)");
    assert_ne!(copy, original);
    assert_eq!(session.selection(), [copy]);
}

#[test]
fn req_editor_001_save_and_load_round_trip() {
    let dir = TempDir::new().expect("temp dir");
    let scene_path = dir.path().join("level.vscene");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    session.create_entity("Sphere");

    let now = Instant::now();
    assert_eq!(session.save_active_scene(now), SaveOutcome::NeedsPath);
    assert_eq!(
        session.save_active_scene_as(&scene_path, now),
        SaveOutcome::Saved
    );
    assert!(!session.is_active_scene_dirty());
    assert!(
        session.preferences_path().exists(),
        "recent files are saved"
    );

    let mut reopened = self::session(&dir);
    assert_eq!(
        reopened.preferences.get_recent_files(),
        std::slice::from_ref(&scene_path)
    );
    assert!(reopened.open_scene(&scene_path));
    assert_eq!(entity_names(&reopened), ["Cube", "Sphere"]);
    assert!(!reopened.is_active_scene_dirty());
}

#[test]
fn req_editor_001_failures_are_reported_as_notices() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);

    assert_eq!(
        session.save_active_scene(Instant::now()),
        SaveOutcome::NoScene
    );
    assert!(!session.open_scene(Path::new("/nonexistent/missing.vscene")));

    let notices = session.take_notices();
    assert_eq!(notices.len(), 2);
    assert_eq!(notices[0].level, NoticeLevel::Warn);
    assert_eq!(notices[1].level, NoticeLevel::Error);
    assert!(notices[1].message.starts_with("Failed to open scene"));
    assert!(session.take_notices().is_empty(), "notices are taken once");
}

#[test]
fn req_editor_001_autosave_waits_for_the_interval() {
    let dir = TempDir::new().expect("temp dir");
    let scene_path = dir.path().join("level.vscene");
    let mut session = session(&dir);
    session.preferences.auto_save = true;
    session.preferences.auto_save_interval_secs = 60;
    session.new_scene();
    session.create_entity("Cube");

    let start = Instant::now();
    assert!(!session.autosave_if_due(start), "a scene without a file");
    session.save_active_scene_as(&scene_path, start);
    assert!(!session.autosave_if_due(start), "nothing changed");

    session.create_entity("Sphere");
    assert!(!session.autosave_if_due(start + Duration::from_secs(59)));
    assert!(session.is_active_scene_dirty());
    assert!(session.autosave_if_due(start + Duration::from_secs(60)));
    session.wait_for_autosave();
    assert!(
        session.is_active_scene_dirty(),
        "a copy is written, the scene is not saved"
    );

    session.preferences.auto_save = false;
    session.create_entity("Light");
    assert!(!session.autosave_if_due(start + Duration::from_secs(600)));
}

#[test]
fn req_editor_001_stop_restores_scene_selection_and_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    assert!(!session.play(), "no scene is open");

    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");
    session.set_selection(vec![cube]);
    let camera_before = session.camera.position();

    assert!(session.play());
    assert_eq!(session.play_state(), PlayState::Playing);
    assert!(!session.play(), "already playing");
    assert!(session.pause());
    assert_eq!(session.play_state(), PlayState::Paused);
    assert!(session.resume());

    session.create_entity("Spawned While Playing");
    session.clear_selection();
    session.camera.orbit(40.0, 10.0, 0.01);
    assert_ne!(session.camera.position(), camera_before);

    assert!(session.stop());
    assert_eq!(session.play_state(), PlayState::Editing);
    assert_eq!(entity_names(&session), ["Cube"]);
    assert_eq!(session.selection(), [cube]);
    assert_eq!(session.camera.position(), camera_before);
    assert!(!session.stop(), "not in play mode");
}

#[test]
fn req_editor_001_selecting_entities_clears_the_asset_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    session.selected_asset_path = Some(dir.path().join("texture.png"));

    session.set_selection(vec![id_of(&session, "Cube")]);

    assert_eq!(session.selected_asset_path, None);
}

#[test]
fn req_editor_018_selecting_an_asset_clears_the_entity_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    session.set_selection(vec![id_of(&session, "Cube")]);

    let texture = dir.path().join("texture.png");
    session.select_asset(texture.clone());

    assert_eq!(session.selected_asset_path, Some(texture));
    assert!(session.selection().is_empty());
}

#[test]
fn req_editor_001_open_and_save_a_project() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("demo");
    std::fs::create_dir_all(&root).expect("project directory");
    ProjectState::create(&root, "Demo").expect("project is created");
    let mut session = session(&dir);

    assert!(session.open_project(&dir.path().join("missing")).is_err());
    assert!(session.project.is_none());
    assert!(!session.save_project(), "no project is loaded");

    session.open_project(&root).expect("project opens");
    assert_eq!(
        session.project.as_ref().map(ProjectState::name),
        Some("Demo")
    );
    assert!(session.asset_registry.is_some());
    assert_eq!(session.recent_projects.len(), 1);
    assert_eq!(
        session.preferences.project.last_project_path,
        Some(root.clone())
    );

    let scene_path = root.join("level.vscene");
    session.new_scene();
    session.create_entity("Cube");
    session.save_active_scene_as(&scene_path, Instant::now());
    session.create_entity("Sphere");
    session.new_scene();
    session.create_entity("Never Saved");
    session.take_notices();

    assert!(session.save_project());
    let notices = session.take_notices();
    assert_eq!(
        notices.last().map(|notice| notice.message.as_str()),
        Some("Project 'Demo' saved, 1 scenes saved, 1 scenes need Save As")
    );

    let reopened = self::session(&dir);
    assert_eq!(
        reopened.recent_projects.len(),
        1,
        "recent projects are saved"
    );
}

#[test]
fn req_editor_009_reparent_skips_what_cannot_or_need_not_move() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    for name in ["Car", "Wheel", "Bolt", "Garage"] {
        session.create_entity(name);
    }
    let [car, wheel, bolt, garage] = ["Car", "Wheel", "Bolt", "Garage"].map(|n| id_of(&session, n));
    let parent_of = |session: &EditorSession, id| {
        let document = session.active_document().expect("a scene is active");
        document.get_entity(id).expect("entity exists").parent
    };
    assert_eq!(session.reparent(&[wheel], Some(car)), 1);
    assert_eq!(session.reparent(&[bolt], Some(wheel)), 1);

    assert_eq!(session.reparent(&[wheel], Some(car)), 0, "already there");
    assert_eq!(session.reparent(&[car], Some(car)), 0, "under itself");
    assert_eq!(
        session.reparent(&[car], Some(bolt)),
        0,
        "under a descendant"
    );
    assert_eq!(parent_of(&session, car), None);

    // Car and its descendant Bolt are moved together: only Car changes parent.
    assert_eq!(session.reparent(&[car, bolt], Some(garage)), 1);
    assert_eq!(parent_of(&session, car), Some(garage));
    assert_eq!(parent_of(&session, bolt), Some(wheel));

    assert_eq!(session.reparent(&[wheel], None), 1);
    assert_eq!(parent_of(&session, wheel), None);
    assert!(session.undo());
    assert_eq!(parent_of(&session, wheel), Some(car));
}

#[test]
fn req_editor_010_duplicate_selects_the_copies() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    assert_eq!(session.duplicate_selected(), 0, "nothing is selected");

    session.create_entity("Cube");
    session.set_selection(vec![id_of(&session, "Cube")]);
    assert_eq!(session.duplicate_selected(), 1);

    assert_eq!(entity_names(&session), ["Cube", "Cube (Copy)"]);
    assert_eq!(session.selection(), [id_of(&session, "Cube (Copy)")]);
    assert!(session.undo());
    assert_eq!(entity_names(&session), ["Cube"]);
}

#[test]
fn req_editor_001_session_code_names_no_window_or_gpu_api() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/session");
    let mut folders = vec![dir];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("session directory") {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }
    let mut checked = 0;
    for path in files {
        let source = std::fs::read_to_string(&path).expect("source file");
        for forbidden in ["wgpu", "winit", "vibe_ui"] {
            assert!(
                !source.contains(forbidden),
                "{} mentions `{forbidden}`",
                path.display()
            );
        }
        checked += 1;
    }
    assert!(checked >= 5, "expected the session's source files");
}
