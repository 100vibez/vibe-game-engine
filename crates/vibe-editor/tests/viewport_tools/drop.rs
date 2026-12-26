//! REQ-EDITOR-030: a model or scene dragged from the Assets pane and dropped on the viewport.

use std::path::{Path, PathBuf};

use egui_kittest::kittest::Queryable;
use glam::Vec3;
use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::EditorSession;

use super::{assert_near, click_button, drag, harness, screen, transform, Shell};

/// A project in `dir` whose content folder holds `robot.glb`, the scene `level.vscene` and
/// `notes.txt`.
pub(super) fn project_session(dir: &TempDir) -> EditorSession {
    let root = dir.path().join("demo");
    ProjectState::create(&root, "Demo").expect("project is created");
    let content = root.join("Content");
    std::fs::create_dir_all(&content).expect("content folder");
    std::fs::write(content.join("robot.glb"), b"").expect("model");
    std::fs::write(content.join("notes.txt"), b"notes").expect("notes");
    write_scene(dir, &content.join("level.vscene"));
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
pub(super) fn tile_centre(harness: &Shell, name: &str) -> egui::Pos2 {
    harness
        .query_all_by_label(name)
        .map(|node| node.rect())
        .find(|rect| rect.height() > 60.0)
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
    let from = tile_centre(&harness, "level.vscene");
    drag(&mut harness, from, centre);

    assert_eq!(harness.state().session.scenes.len(), 2);
    assert_eq!(entity_names(&harness), ["Statue"]);
    let active: Option<PathBuf> = harness
        .state()
        .session
        .scenes
        .active_scene()
        .and_then(|scene| scene.path().map(Path::to_path_buf));
    assert!(active.is_some_and(|path| path.ends_with("level.vscene")));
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

/// Drags the tile `name` over the viewport and drops it there. Returns whether the drag
/// carried something while it was held over the viewport.
fn drag_tile_to_viewport(harness: &mut Shell, name: &str) -> bool {
    let from = tile_centre(harness, name);
    let to = harness.state().viewport.rect.center();
    harness.hover_at(from);
    harness.drag_at(from);
    harness.run();
    for step in [0.25, 0.5, 0.75, 1.0] {
        harness.hover_at(from.lerp(to, step));
        harness.run();
    }
    let carried = egui::DragAndDrop::has_any_payload(&harness.ctx);
    harness.drop_at(to);
    harness.run();
    carried
}

#[test]
fn req_editor_030_the_viewport_takes_no_folders_and_images() {
    let dir = TempDir::new().expect("temp dir");
    let session = project_session(&dir);
    let content = dir.path().join("demo").join("Content");
    std::fs::create_dir(content.join("Props")).expect("folder");
    let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 30, 30, 255]));
    image.save(content.join("brick.png")).expect("image");
    let mut harness = harness(session);
    // The smallest tiles of the grid, so that the five fit in one row of the pane.
    let slider = egui::accesskit::Role::Slider;
    harness.get_by_role(slider).set_value_accesskit(64.0);
    harness.run();

    // An image can be dragged, onto a folder of its pane (REQ-EDITOR-276).
    for (name, is_carried) in [("Props", false), ("brick.png", true)] {
        let carried = drag_tile_to_viewport(&mut harness, name);
        assert_eq!(carried, is_carried, "{name}");
    }
    assert!(content.join("brick.png").is_file());
    assert!(entity_names(&harness).is_empty());
    assert_eq!(harness.state().session.scenes.len(), 1);
    assert!(!harness.state().session.can_undo());

    // The tile of a model, dragged the same way, is.
    assert!(drag_tile_to_viewport(&mut harness, "robot.glb"));
    assert_eq!(entity_names(&harness), ["robot"]);
}

#[test]
fn req_editor_116_a_model_dropped_on_the_hierarchy_is_added() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(project_session(&dir));

    let from = tile_centre(&harness, "robot.glb");
    let to = harness.get_by_label("This scene is empty").rect().center();
    drag(&mut harness, from, to);

    assert_eq!(entity_names(&harness), ["robot"]);
    assert_near(transform(&harness, "robot").position, Vec3::ZERO, 1e-6);
    harness.state_mut().session.undo();
    assert!(entity_names(&harness).is_empty());
}
