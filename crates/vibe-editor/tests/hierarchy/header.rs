//! REQ-EDITOR-116 and REQ-EDITOR-117: the Add button and the empty states.

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_theme, EditorShell};

use super::{click, names, right_click, shell, Shell};

/// A shell with an empty scene.
fn empty_scene(dir: &TempDir) -> Shell {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness
}

#[test]
fn req_editor_116_the_add_button_opens_the_create_menu() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    click(&mut harness, "Add entity");
    click(&mut harness, "Plane");

    assert_eq!(
        names(&harness),
        ["Cube", "Wheel", "Sphere", "Light", "Plane"]
    );
}

#[test]
fn req_editor_117_an_empty_scene_says_what_to_do() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = empty_scene(&dir);

    harness.get_by_label("This scene is empty");
    harness.get_by_label("Add an entity with + or drop a model from Assets");
    harness.get_by_label("Search entities");

    right_click(&mut harness, "This scene is empty");
    click(&mut harness, "Create");
    click(&mut harness, "Empty Entity");
    assert_eq!(names(&harness), ["New Entity"]);
}
