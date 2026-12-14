//! Tests of the tools of the Viewport pane with no window (REQ-EDITOR-024 to REQ-EDITOR-030); its controls, camera and snapping (REQ-EDITOR-140 to REQ-EDITOR-146) are in [`controls`], [`camera`] and [`snapping`], the drops from the Assets pane (REQ-EDITOR-030) in [`drop`].
//!
//! Points of the scene are found on screen with the session's camera. With the default camera an entity at the origin gets a gizmo 1.5 units long: its X arrow runs from (0, 0, 0) to (1.5, 0, 0) and its rings have a radius of 1.2.
mod camera;
mod controls;
mod drop;
mod group;
mod hierarchy;
mod keys;
mod local_axes;
mod menu;
mod no_gizmo;
mod overlays;
mod snapping;

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotOptions};
use glam::{Quat, Vec3};
use tempfile::TempDir;
use uuid::Uuid;
use vibe_core::Transform;
use vibe_editor::session::{EditorSession, GizmoMode, PlayState};
use vibe_editor::shell::{install_theme, EditorShell};
use vibe_scene::SceneBuilderExt;

type Shell = Harness<'static, EditorShell>;

/// The size of the window: tall enough for a row of tiles in the Assets pane.
const SIZE: egui::Vec2 = egui::vec2(1280.0, 1000.0);

/// How many pixels of the picture with the cube may differ between two GPUs.
const EDGE_PIXELS: usize = 100;

/// A session with a new scene that holds the entities, each a cube with its transform.
fn session(dir: &TempDir, entities: &[(&str, Transform)]) -> EditorSession {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    for (name, transform) in entities {
        let document = session.active_document_mut().expect("a scene is open");
        let mut cube = document.spawn_cube().into_entity();
        cube.name = (*name).to_string();
        cube.transform = *transform;
        document.add_entity(cube);
    }
    session
}

fn harness(session: EditorSession) -> Shell {
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_step_dt(0.25)
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness
}

/// A shell with one entity, Cube, at the origin, selected.
fn shell_with_selected_cube(dir: &TempDir) -> Shell {
    let mut session = session(dir, &[("Cube", Transform::IDENTITY)]);
    session.set_selection(vec![id_in(&session, "Cube")]);
    harness(session)
}

fn id_in(session: &EditorSession, name: &str) -> Uuid {
    session
        .active_document()
        .expect("a scene is open")
        .entities
        .iter()
        .find(|entity| entity.name == name)
        .unwrap_or_else(|| panic!("entity {name} exists"))
        .id
}

fn id(harness: &Shell, name: &str) -> Uuid {
    id_in(&harness.state().session, name)
}

fn transform(harness: &Shell, name: &str) -> Transform {
    let session = &harness.state().session;
    let document = session.active_document().expect("a scene is open");
    document
        .get_entity(id(harness, name))
        .expect("entity")
        .transform
}

fn selection(harness: &Shell) -> Vec<Uuid> {
    harness.state().session.selection().to_vec()
}

/// Where a point of the scene appears in the window.
fn screen(harness: &Shell, point: Vec3) -> egui::Pos2 {
    let shell = harness.state();
    let rect = shell.viewport.rect;
    let view_projection = shell
        .session
        .camera
        .view_projection_matrix(rect.width() / rect.height());
    let clip = view_projection * point.extend(1.0);
    let (x, y) = (clip.x / clip.w, clip.y / clip.w);
    egui::pos2(
        rect.left() + (0.5 + x * 0.5) * rect.width(),
        rect.top() + (0.5 - y * 0.5) * rect.height(),
    )
}

/// Presses and releases the left button at `pos` with `modifiers` held.
fn click_at(harness: &mut Shell, pos: egui::Pos2, modifiers: egui::Modifiers) {
    harness.hover_at(pos);
    harness.event(egui::Event::ModifiersChanged(modifiers));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        });
    }
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run();
}

/// Clicks where the point `point` of the scene appears, with `modifiers` held.
fn click_in_scene(harness: &mut Shell, point: Vec3, modifiers: egui::Modifiers) {
    let pos = screen(harness, point);
    click_at(harness, pos, modifiers);
}

/// Drags with the left button from `from` to `to`, in steps.
fn drag(harness: &mut Shell, from: egui::Pos2, to: egui::Pos2) {
    harness.hover_at(from);
    harness.drag_at(from);
    harness.run();
    for step in [0.25, 0.5, 0.75, 1.0] {
        harness.hover_at(from.lerp(to, step));
        harness.run();
    }
    harness.drop_at(to);
    harness.run();
}

/// Drags the gizmo from the point `from` of the scene to the point `to`.
fn drag_in_scene(harness: &mut Shell, from: Vec3, to: Vec3) {
    let (from, to) = (screen(harness, from), screen(harness, to));
    drag(harness, from, to);
}

fn click_button(harness: &mut Shell, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

fn is_shown_selected(harness: &Shell, label: &str) -> bool {
    let toggled = harness.get_by_label(label).accesskit_node().toggled();
    toggled == Some(egui::accesskit::Toggled::True)
}

fn is_disabled(harness: &Shell, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().is_disabled()
}

fn assert_near(actual: Vec3, expected: Vec3, tolerance: f32) {
    assert!(
        actual.distance(expected) <= tolerance,
        "{actual} is not within {tolerance} of {expected}"
    );
}

// --- REQ-EDITOR-024: picking ---------------------------------------------------------------

#[test]
fn req_editor_024_a_click_selects_the_entity_under_the_pointer_or_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let far = Transform::from_xyz(3.0, 0.0, 0.0);
    let mut harness = harness(session(
        &dir,
        &[("Cube", Transform::IDENTITY), ("Far", far)],
    ));
    let (cube, far) = (id(&harness, "Cube"), id(&harness, "Far"));

    click_in_scene(&mut harness, Vec3::ZERO, egui::Modifiers::NONE);
    assert_eq!(selection(&harness), [cube]);

    click_in_scene(&mut harness, Vec3::X * 3.0, egui::Modifiers::NONE);
    assert_eq!(selection(&harness), [far]);

    let empty = harness.state().viewport.rect.left_bottom() + egui::vec2(20.0, -20.0);
    click_at(&mut harness, empty, egui::Modifiers::NONE);
    assert!(selection(&harness).is_empty());
}

#[test]
fn req_editor_024_ctrl_click_toggles_and_alt_click_does_not_select() {
    let dir = TempDir::new().expect("temp dir");
    let far = Transform::from_xyz(3.0, 0.0, 0.0);
    let mut harness = harness(session(
        &dir,
        &[("Cube", Transform::IDENTITY), ("Far", far)],
    ));
    let (cube, far) = (id(&harness, "Cube"), id(&harness, "Far"));
    let (cube_at, far_at) = (
        screen(&harness, Vec3::ZERO),
        screen(&harness, Vec3::X * 3.0),
    );

    click_at(&mut harness, far_at, egui::Modifiers::NONE);
    click_at(&mut harness, cube_at, egui::Modifiers::COMMAND);
    assert_eq!(selection(&harness), [far, cube]);
    click_at(&mut harness, cube_at, egui::Modifiers::COMMAND);
    assert_eq!(selection(&harness), [far]);
    let empty = harness.state().viewport.rect.left_bottom() + egui::vec2(20.0, -20.0);
    click_at(&mut harness, empty, egui::Modifiers::COMMAND);
    assert_eq!(selection(&harness), [far]);

    click_at(&mut harness, cube_at, egui::Modifiers::ALT);
    assert_eq!(selection(&harness), [far]);
}

#[test]
fn req_editor_024_the_hit_test_follows_rotation_and_skips_disabled_entities() {
    let dir = TempDir::new().expect("temp dir");
    // A beam four units long along X, turned a quarter around Y: it now lies along Z.
    let beam = Transform {
        position: Vec3::ZERO,
        rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        scale: Vec3::new(4.0, 0.2, 0.2),
    };
    let hidden = Transform::from_xyz(-3.0, 0.0, 0.0);
    let mut session = session(&dir, &[("Beam", beam), ("Hidden", hidden)]);
    let hidden_id = id_in(&session, "Hidden");
    let document = session.active_document_mut().expect("scene");
    document.get_entity_mut(hidden_id).expect("entity").enabled = false;
    let mut harness = harness(session);
    let beam = id(&harness, "Beam");
    // No gizmo, whose handles would take the clicks near the selected beam.
    click_button(&mut harness, "Select tool");

    click_in_scene(&mut harness, Vec3::Z * 1.5, egui::Modifiers::NONE);
    assert_eq!(selection(&harness), [beam]);
    click_in_scene(&mut harness, Vec3::X * 1.5, egui::Modifiers::NONE);
    assert!(
        selection(&harness).is_empty(),
        "the beam no longer lies there"
    );
    click_in_scene(&mut harness, Vec3::X * -3.0, egui::Modifiers::NONE);
    assert!(
        selection(&harness).is_empty(),
        "a disabled entity is not hit"
    );
}

#[test]
fn req_editor_024_a_click_on_a_handle_keeps_the_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    let cube = id(&harness, "Cube");

    // The X arrow reaches past the cube, where a click would otherwise clear the selection.
    click_in_scene(&mut harness, Vec3::X * 1.3, egui::Modifiers::NONE);
    assert_eq!(selection(&harness), [cube]);
    assert_eq!(transform(&harness, "Cube").position, Vec3::ZERO);
}

// --- REQ-EDITOR-025: tools and gizmo -------------------------------------------------------

#[test]
fn req_editor_025_the_toolbar_chooses_the_tool() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    let tools = [
        ("Select tool", GizmoMode::Select),
        ("Move tool", GizmoMode::Translate),
        ("Rotate tool", GizmoMode::Rotate),
        ("Scale tool", GizmoMode::Scale),
    ];
    assert_eq!(harness.state().session.gizmo_mode, GizmoMode::Translate);
    for (label, mode) in tools {
        click_button(&mut harness, label);
        assert_eq!(harness.state().session.gizmo_mode, mode);
        for (other, _) in tools {
            assert_eq!(
                is_shown_selected(&harness, other),
                other == label,
                "{other}"
            );
        }
    }
}

#[test]
fn req_editor_025_no_gizmo_with_select_or_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);

    click_button(&mut harness, "Select tool");
    drag_in_scene(&mut harness, Vec3::X * 1.0, Vec3::X * 2.0);
    assert_eq!(transform(&harness, "Cube").position, Vec3::ZERO);

    click_button(&mut harness, "Move tool");
    click_button(&mut harness, "Play");
    drag_in_scene(&mut harness, Vec3::X * 1.0, Vec3::X * 2.0);
    assert_eq!(transform(&harness, "Cube").position, Vec3::ZERO);
    assert!(!harness.state().session.is_dragging_transform());
}

#[test]
fn req_editor_025_the_move_gizmo_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir, &[("Cube", Transform::IDENTITY)]);
    session.set_selection(vec![id_in(&session, "Cube")]);
    // The lines of the grid are one pixel wide, and no two GPUs draw them alike.
    session.show_grid = false;
    let builder = || {
        Harness::builder()
            .with_size(egui::vec2(1280.0, 720.0))
            .with_context_setup(install_theme)
    };
    let ui = |ui: &mut egui::Ui, shell: &mut EditorShell| shell.ui(ui);
    // The first run tells the size of the pane, and then the picture is drawn for it.
    let mut harness = builder().build_ui_state(ui, EditorShell::new(session));
    harness.run();
    let mut shell = harness.into_state();
    let mut renderer = crate::support::painter::renderer();
    renderer.draw_viewport(&mut shell);

    let mut harness = builder().renderer(renderer).build_ui_state(ui, shell);
    harness.run();
    harness.remove_cursor();
    harness.run();
    // GPUs do not agree on each pixel along the edge of a mesh.
    let options = SnapshotOptions::new().max_failed_pixels(EDGE_PIXELS);
    harness.snapshot_options("viewport_move_gizmo", &options);
}

// --- REQ-EDITOR-026: dragging a handle -----------------------------------------------------

#[test]
fn req_editor_026_the_move_arrow_moves_along_its_axis() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    let camera = harness.state().session.camera.position();

    drag_in_scene(&mut harness, Vec3::X * 1.0, Vec3::X * 2.0);

    let moved = transform(&harness, "Cube");
    assert!((moved.position.x - 1.0).abs() < 0.3, "{}", moved.position);
    assert_eq!((moved.position.y, moved.position.z), (0.0, 0.0));
    assert_eq!(moved.rotation, Quat::IDENTITY);
    assert_eq!(moved.scale, Vec3::ONE);
    assert_eq!(harness.state().session.camera.position(), camera);
}

#[test]
fn req_editor_026_the_rotate_ring_turns_around_its_axis() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    click_button(&mut harness, "Rotate tool");

    // The Y ring, from its point nearest the camera to a point a third of a turn away.
    let on_ring = |angle: f32| Vec3::new(angle.sin(), 0.0, angle.cos()) * 1.2;
    let start = std::f32::consts::FRAC_PI_4;
    drag_in_scene(&mut harness, on_ring(start), on_ring(start + 0.5));

    let turned = transform(&harness, "Cube");
    let (axis, angle) = turned.rotation.to_axis_angle();
    assert!(angle > 0.2, "turned by {angle}");
    assert!(axis.y.abs() > 0.99, "around {axis}");
    assert_eq!(turned.position, Vec3::ZERO);
    assert_eq!(turned.scale, Vec3::ONE);
}

#[test]
fn req_editor_026_the_scale_handle_scales_its_axis() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    click_button(&mut harness, "Scale tool");

    drag_in_scene(&mut harness, Vec3::X * 1.5, Vec3::X * 2.25);

    let scaled = transform(&harness, "Cube");
    // About 2.25 / 1.5; the handle is grabbed on the near face of its box.
    assert!(
        scaled.scale.x > 1.25 && scaled.scale.x < 2.0,
        "{}",
        scaled.scale
    );
    assert_eq!((scaled.scale.y, scaled.scale.z), (1.0, 1.0));
    assert_eq!(scaled.position, Vec3::ZERO);
}

// --- REQ-EDITOR-027: one undo step per drag ------------------------------------------------

#[test]
fn req_editor_027_each_drag_is_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    harness
        .state_mut()
        .session
        .scenes
        .active_scene_mut()
        .expect("scene")
        .mark_clean();

    drag_in_scene(&mut harness, Vec3::X * 1.0, Vec3::X * 2.0);
    let first = transform(&harness, "Cube").position;
    assert!(harness.state().session.is_active_scene_dirty());
    // The second drag starts on the arrow of the moved gizmo.
    drag_in_scene(&mut harness, first + Vec3::X, first + Vec3::X * 2.0);
    let second = transform(&harness, "Cube").position;
    assert!(second.x > first.x + 0.5, "{first} -> {second}");

    harness.state_mut().session.undo();
    assert_near(transform(&harness, "Cube").position, first, 1e-6);
    harness.state_mut().session.undo();
    assert_eq!(transform(&harness, "Cube").position, Vec3::ZERO);
    harness.state_mut().session.redo();
    assert_near(transform(&harness, "Cube").position, first, 1e-6);
}

// --- REQ-EDITOR-028: Focus -----------------------------------------------------------------

#[test]
fn req_editor_028_focus_brings_the_selection_into_view() {
    let dir = TempDir::new().expect("temp dir");
    let entities = [
        ("Near", Transform::from_xyz(40.0, 0.0, 0.0)),
        (
            "Wide",
            Transform {
                scale: Vec3::splat(6.0),
                ..Transform::from_xyz(46.0, 0.0, 2.0)
            },
        ),
    ];
    let mut harness = harness(session(&dir, &entities));
    assert!(is_disabled(&harness, "Focus on selection"));
    let (yaw, pitch) = {
        let camera = &harness.state().session.camera;
        (camera.yaw, camera.pitch)
    };

    let both = vec![id(&harness, "Near"), id(&harness, "Wide")];
    harness.state_mut().session.set_selection(both);
    harness.run();
    click_button(&mut harness, "Focus on selection");

    let camera = harness.state().session.camera.clone();
    assert_eq!((camera.yaw, camera.pitch), (yaw, pitch));
    let rect = harness.state().viewport.rect;
    for (_, entity) in &entities {
        for corner in 0..8 {
            let sign = |bit: u32| if corner & bit == 0 { -0.5 } else { 0.5 };
            let offset = Vec3::new(sign(1), sign(2), sign(4)) * entity.scale;
            let point = screen(&harness, entity.position + offset);
            assert!(rect.contains(point), "{point:?} is outside {rect:?}");
        }
    }
    let middle = screen(&harness, camera.target);
    assert!(middle.distance(rect.center()) < 1.0);
}

// --- REQ-EDITOR-029: play controls ---------------------------------------------------------

#[test]
fn req_editor_029_play_pause_resume_and_stop() {
    let dir = TempDir::new().expect("temp dir");
    let empty = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let harness_without_scene = harness(empty);
    for label in ["Play", "Pause", "Stop"] {
        assert!(is_disabled(&harness_without_scene, label), "{label}");
    }

    let mut harness = shell_with_selected_cube(&dir);
    harness.get_by_label("Editing");
    assert!(!is_disabled(&harness, "Play"));
    assert!(is_disabled(&harness, "Pause") && is_disabled(&harness, "Stop"));

    click_button(&mut harness, "Play");
    assert_eq!(harness.state().session.play_state(), PlayState::Playing);
    harness.get_by_label("Playing");
    assert!(is_disabled(&harness, "Play"));
    assert!(!is_disabled(&harness, "Pause") && !is_disabled(&harness, "Stop"));

    click_button(&mut harness, "Pause");
    assert_eq!(harness.state().session.play_state(), PlayState::Paused);
    harness.get_by_label("Paused");
    click_button(&mut harness, "Resume");
    assert_eq!(harness.state().session.play_state(), PlayState::Playing);

    click_button(&mut harness, "Stop");
    assert_eq!(harness.state().session.play_state(), PlayState::Editing);
    harness.get_by_label("Editing");
}
