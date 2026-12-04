//! REQ-EDITOR-030: a model or scene dragged from the Assets pane and dropped on the viewport.

use std::path::{Path, PathBuf};

use egui_kittest::kittest::Queryable;
use glam::Vec3;
use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::EditorSession;

use super::{assert_near, click_button, drag, harness, screen, transform, Shell};

/// A project in `dir` whose content folder holds `robot.glb`, the scene `level.scene.json` and
/// `notes.txt`.
fn project_session(dir: &TempDir) -> EditorSession {
    let root = dir.path().join("demo");
    ProjectState::create(&root, "Demo").expect("project is created");
    let content = root.join("Content");
    std::fs::create_dir_all(&content).expect("content folder");
    std::fs::write(content.join("robot.glb"), b"").expect("model");
    std::fs::write(content.join("notes.txt"), b"notes").expect("notes");
    write_scene(dir, &content.join("level.scene.json"));
    let preferences = dir.path().join("config").join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    session.open_project(&root).expect("project opens");
    session.new_scene();
    session
}

/// Saves a scene with one entity, Statue, from a session of its own.
fn write_scene(dir: &TempDir, path: &Path) {
    let preferences = dir.path().join("writer").join("preferences.json");
    let mut writer = EditorSession::with_preferences_path(preferences);
    writer.new_scene();
    writer.create_entity("Statue");
    writer.save_active_scene_as(path, std::time::Instant::now());
}

/// The centre of the tile of the Assets pane called `name`.
fn tile_centre(harness: &Shell, name: &str) -> egui::Pos2 {
    harness
        .query_all_by_label(name)
        .map(|node| node.rect())
        .find(|rect| (rect.height() - 96.0).abs() < 0.5)
        .unwrap_or_else(|| panic!("a tile called {name}"))
        .center()
}

fn entity_names(harness: &Shell) -> Vec<String> {
    let document = harness.state().session.active_document().expect("scene");
    document.entities.iter().map(|e| e.name.clone()).collect()
}

#[test]
fn req_editor_030_a_dropped_model_lands_on_the_ground_under_the_pointer() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(project_session(&dir));
    let target = Vec3::new(2.0, 0.0, 1.0);

    let (from, to) = (tile_centre(&harness, "robot.glb"), screen(&harness, target));
    drag(&mut harness, from, to);

    assert_eq!(entity_names(&harness), ["robot"]);
    assert_near(transform(&harness, "robot").position, target, 0.05);
    harness.state_mut().session.undo();
    assert!(entity_names(&harness).is_empty());
}

#[test]
fn req_editor_030_a_dropped_scene_is_opened() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(project_session(&dir));

    let centre = harness.state().viewport.rect.center();
    let from = tile_centre(&harness, "level.scene.json");
    drag(&mut harness, from, centre);

    assert_eq!(harness.state().session.scenes.len(), 2);
    assert_eq!(entity_names(&harness), ["Statue"]);
    let active: Option<PathBuf> = harness
        .state()
        .session
        .scenes
        .active_scene()
        .and_then(|scene| scene.path().map(Path::to_path_buf));
    assert!(active.is_some_and(|path| path.ends_with("level.scene.json")));
}

#[test]
fn req_editor_030_no_model_is_added_during_play() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(project_session(&dir));
    click_button(&mut harness, "Play");

    let centre = harness.state().viewport.rect.center();
    let from = tile_centre(&harness, "robot.glb");
    drag(&mut harness, from, centre);

    assert!(entity_names(&harness).is_empty());
    click_button(&mut harness, "Console");
    harness.get_by_label_contains("Cannot add a model during Play");
}

#[test]
fn req_editor_030_only_models_and_scenes_are_dropped() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(project_session(&dir));

    let centre = harness.state().viewport.rect.center();
    let from = tile_centre(&harness, "notes.txt");
    drag(&mut harness, from, centre);

    assert!(entity_names(&harness).is_empty());
    assert_eq!(harness.state().session.scenes.len(), 1);
    assert!(!harness.state().session.can_undo());
}
