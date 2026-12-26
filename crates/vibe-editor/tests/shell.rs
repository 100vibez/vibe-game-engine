//! Tests of the egui shell with no window: widgets are found by their accessible name.
//!
//! REQ-EDITOR-002 (menu bar and docked panes) and REQ-EDITOR-004 (camera navigation).

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_theme, EditorShell};

/// What the Inspector says when nothing is selected (REQ-EDITOR-011).
const INSPECTOR_EMPTY: &str = "Nothing selected";
/// What the Assets pane shows while no project is open, as in these tests.
const ASSETS_WITHOUT_PROJECT: &str = "No project is open";

/// A session whose preferences live in `dir`, with or without an open scene.
fn session(dir: &TempDir, with_scene: bool) -> EditorSession {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    if with_scene {
        session.new_scene();
    }
    session
}

fn harness(session: EditorSession) -> Harness<'static, EditorShell> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        )
}

/// Opens a menu of the menu bar and clicks one of its items.
fn click_menu(harness: &mut Harness<'static, EditorShell>, menu: &str, item: &str) {
    harness.get_by_label(menu).click();
    harness.run();
    harness.get_by_label(item).click();
    harness.run();
}

fn entity_count(harness: &Harness<'static, EditorShell>) -> usize {
    harness
        .state()
        .session
        .active_document()
        .map_or(0, |document| document.entities.len())
}

#[test]
fn req_editor_002_default_layout_shows_every_pane() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, true));
    harness.run();

    for title in ["Hierarchy", "Viewport", "Inspector", "Assets", "Console"] {
        harness.get_by_label(title);
    }
    for menu in ["File", "Edit", "Entity", "Window"] {
        harness.get_by_label(menu);
    }
    harness.get_by_label(INSPECTOR_EMPTY);
    harness.get_by_label(ASSETS_WITHOUT_PROJECT);
}

#[test]
fn req_editor_002_tabs_switch_and_reset_layout_restores_them() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, true));
    harness.run();
    assert!(harness
        .query_by_label_contains("Created new scene")
        .is_none());

    harness.get_by_label("Console").click();
    harness.run();
    harness.get_by_label_contains("[INFO] Created new scene");
    assert!(harness.query_by_label(ASSETS_WITHOUT_PROJECT).is_none());

    click_menu(&mut harness, "Window", "Reset Layout");
    harness.get_by_label(ASSETS_WITHOUT_PROJECT);
    assert!(harness
        .query_by_label_contains("Created new scene")
        .is_none());
}

#[test]
fn req_editor_002_menu_creates_an_entity_and_undoes_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, true));
    harness.run();
    assert_eq!(entity_count(&harness), 0);

    harness.get_by_label("Edit").click();
    harness.run();
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
    harness.get_by_label("Edit").click();
    harness.run();

    click_menu(&mut harness, "Entity", "Create Empty");
    assert_eq!(entity_count(&harness), 1);
    assert!(harness.state().session.is_active_scene_dirty());

    click_menu(&mut harness, "Edit", "Undo Create entity 'Empty'");
    assert_eq!(entity_count(&harness), 0);

    click_menu(&mut harness, "Edit", "Redo Create entity 'Empty'");
    assert_eq!(entity_count(&harness), 1);
}

#[test]
fn req_editor_002_file_menu_opens_a_scene_and_requests_exit() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, false));
    harness.run();
    // The Hierarchy and the Viewport both say so.
    assert_eq!(harness.query_all_by_label("No scene is open").count(), 2);
    harness.get_by_label("Entity").click();
    harness.run();
    assert!(harness
        .get_by_label("Create Empty")
        .accesskit_node()
        .is_disabled());
    harness.get_by_label("Entity").click();
    harness.run();

    click_menu(&mut harness, "File", "New Scene");
    assert_eq!(harness.state().session.scenes.len(), 1);
    assert_eq!(harness.query_all_by_label("No scene is open").count(), 0);

    assert!(!harness.state().exit_requested());
    click_menu(&mut harness, "File", "Exit");
    assert!(harness.state().exit_requested());
}

#[test]
fn req_editor_004_wheel_zooms_and_alt_left_drag_orbits() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, true));
    harness.run();
    let centre = harness.state().viewport.rect.center();
    let start = harness.state().session.camera.position();

    harness.hover_at(centre);
    harness.run();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 3.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    let zoomed = harness.state().session.camera.position();
    assert!(
        zoomed.length() < start.length(),
        "scrolling up moves the camera closer: {start} -> {zoomed}"
    );

    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    harness.drag_at(centre);
    harness.run();
    harness.hover_at(centre + egui::vec2(80.0, 0.0));
    harness.run();
    harness.drop_at(centre + egui::vec2(80.0, 0.0));
    harness.run();
    let orbited = harness.state().session.camera.position();
    assert!(
        (orbited.length() - zoomed.length()).abs() < 1e-3,
        "an orbit keeps the distance"
    );
    assert!(
        (orbited - zoomed).length() > 0.1,
        "an Alt drag orbits the camera: {zoomed} -> {orbited}"
    );
}

/// Drags `button` across the viewport by `delta` while Alt is held, and returns the camera
/// position and its distance from the focus point before and after.
fn alt_drag(button: egui::PointerButton, delta: egui::Vec2) -> [(glam::Vec3, f32); 2] {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, true));
    harness.run();
    let centre = harness.state().viewport.rect.center();
    let camera = |harness: &Harness<'static, EditorShell>| {
        let camera = &harness.state().session.camera;
        (camera.position(), camera.distance)
    };
    let before = camera(&harness);

    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: egui::Modifiers::ALT,
    };
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    harness.hover_at(centre);
    harness.event(press(centre, true));
    harness.run();
    harness.hover_at(centre + delta);
    harness.run();
    harness.event(press(centre + delta, false));
    harness.run();
    [before, camera(&harness)]
}

#[test]
fn req_editor_004_alt_middle_drag_pans() {
    let [(start, start_distance), (end, end_distance)] =
        alt_drag(egui::PointerButton::Middle, egui::vec2(80.0, 0.0));
    assert!((end - start).length() > 0.1, "{start} -> {end}");
    assert!(
        (end_distance - start_distance).abs() < 1e-4,
        "a pan keeps the distance to the focus point"
    );
}

#[test]
fn req_editor_004_alt_right_drag_zooms() {
    let [(_, start_distance), (_, end_distance)] =
        alt_drag(egui::PointerButton::Secondary, egui::vec2(0.0, 80.0));
    assert!(
        (end_distance - start_distance).abs() > 0.1,
        "{start_distance} -> {end_distance}"
    );
}

#[test]
fn req_editor_004_a_drag_without_alt_leaves_the_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, true));
    harness.run();
    let centre = harness.state().viewport.rect.center();
    let start = harness.state().session.camera.position();

    harness.drag_at(centre);
    harness.run();
    harness.hover_at(centre + egui::vec2(80.0, 40.0));
    harness.run();
    harness.drop_at(centre + egui::vec2(80.0, 40.0));
    harness.run();

    assert_eq!(harness.state().session.camera.position(), start);
}

#[test]
fn req_editor_002_default_layout_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir, true);
    session.create_entity("Cube");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness.snapshot("default_layout");
}
