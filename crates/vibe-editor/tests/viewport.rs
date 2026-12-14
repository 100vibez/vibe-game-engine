//! REQ-EDITOR-003: the viewport pane shows the active scene, drawn with no window.
//!
//! The scene is rendered into the viewport's texture on a real GPU or a software driver, and
//! the picture is read back. What the picture shows is in `viewport_renderer.rs`.

use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, NewEntity};
use vibe_editor::shell::{install_theme, EditorShell};

use crate::support::viewport::{differing, Viewport, SIZE};

fn shell(dir: &TempDir) -> EditorShell {
    let session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let mut shell = EditorShell::new(session);
    shell.viewport.size_px = SIZE;
    shell
}

#[test]
fn req_editor_003_viewport_draws_grid_entities_and_follows_the_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut viewport = Viewport::new();
    let mut shell = shell(&dir);

    // No scene: the grid alone, at the size the pane asked for.
    let grid_only = viewport.render(&mut shell);
    assert_eq!(viewport.target.size(), SIZE);
    assert!(shell.viewport.texture.is_some());
    shell.session.show_grid = false;
    let background = viewport.render(&mut shell);
    shell.session.show_grid = true;
    let grid_pixels = differing(&background, &grid_only);
    assert!(grid_pixels > 500, "the grid drew {grid_pixels} pixels");

    // An empty scene looks the same as no scene.
    shell.session.new_scene();
    let empty_scene = viewport.render(&mut shell);
    assert_eq!(differing(&grid_only, &empty_scene), 0);

    // An entity changes the picture.
    shell.session.create(NewEntity::Cube);
    let with_entity = viewport.render(&mut shell);
    let entity_pixels = differing(&empty_scene, &with_entity);
    assert!(
        entity_pixels > 500,
        "the entity drew {entity_pixels} pixels"
    );

    // Moving the camera changes the picture.
    shell.session.camera.orbit(60.0, 20.0, 0.01);
    let orbited = viewport.render(&mut shell);
    assert!(differing(&with_entity, &orbited) > 500);

    // Undoing the creation brings back the picture of the empty scene.
    shell.session.camera = Default::default();
    shell.session.undo();
    let undone = viewport.render(&mut shell);
    assert_eq!(differing(&empty_scene, &undone), 0);
}

#[test]
fn req_editor_003_viewport_target_follows_the_pane_size() {
    let dir = TempDir::new().expect("temp dir");
    let mut viewport = Viewport::new();
    let mut shell = shell(&dir);

    viewport.draw(&mut shell);
    assert_eq!(viewport.target.size(), SIZE);

    shell.viewport.size_px = [320, 200];
    viewport.draw(&mut shell);
    assert_eq!(viewport.target.size(), [320, 200]);

    // A pane with no area keeps the last size.
    shell.viewport.size_px = [0, 200];
    viewport.draw(&mut shell);
    assert_eq!(viewport.target.size(), [320, 200]);
}

#[test]
fn req_editor_003_the_pane_asks_for_its_size_in_physical_pixels() {
    let dir = TempDir::new().expect("temp dir");
    let session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    // Two physical pixels per point, as on a Retina display.
    let in_pixels = |rect: egui::Rect| {
        [rect.width(), rect.height()].map(|points| (points * 2.0).round() as u32)
    };

    let pane = harness.state().viewport.rect;
    assert!(pane.width() > 100.0 && pane.height() > 100.0, "{pane:?}");
    assert_eq!(harness.state().viewport.size_px, in_pixels(pane));

    harness.set_size(egui::vec2(1000.0, 600.0));
    harness.run();
    let resized = harness.state().viewport.rect;
    assert!(resized.width() < pane.width(), "{pane:?} -> {resized:?}");
    assert_eq!(harness.state().viewport.size_px, in_pixels(resized));

    // The picture is rendered at that size.
    let mut viewport = Viewport::new();
    viewport.draw(harness.state_mut());
    assert_eq!(viewport.target.size(), in_pixels(resized));
}

#[test]
fn req_editor_003_a_pane_with_no_area_keeps_the_last_size() {
    let dir = TempDir::new().expect("temp dir");
    let session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    let mut viewport = Viewport::new();
    viewport.draw(harness.state_mut());
    let size = viewport.target.size();
    assert!(size[0] > 100 && size[1] > 100, "{size:?}");

    // A window made as small as it gets, as when it is minimized: the pane has no area.
    harness.set_size(egui::vec2(0.0, 0.0));
    harness.run();
    let asked = harness.state().viewport.size_px;
    assert!(asked.contains(&0), "the pane asks for {asked:?}");
    viewport.draw(harness.state_mut());
    assert_eq!(viewport.target.size(), size);
}
