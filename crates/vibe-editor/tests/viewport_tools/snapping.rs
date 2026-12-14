//! Snapping of the transform tools to steps (REQ-EDITOR-141).

use super::*;

fn is_multiple(value: f32, step: f32) -> bool {
    let steps = value / step;
    (steps - steps.round()).abs() < 1e-3
}

/// Drags the X arrow of the cube from 1 to `to` along X, with `modifiers` held.
fn move_x(harness: &mut Shell, to: f32, modifiers: egui::Modifiers) {
    harness.event(egui::Event::ModifiersChanged(modifiers));
    drag_in_scene(harness, Vec3::X * 1.0, Vec3::X * to);
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run();
}

#[test]
fn req_editor_141_the_button_turns_snapping_on_and_off() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    assert!(!harness.state().session.snapping.on);
    assert!(!is_shown_selected(&harness, "Snapping"));
    click_button(&mut harness, "Snapping");
    assert!(harness.state().session.snapping.on);
    assert!(is_shown_selected(&harness, "Snapping"));
    assert!(harness.query_by_label("Snapping steps").is_some());
}

#[test]
fn req_editor_141_a_move_snaps_to_the_grid_of_the_world() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    move_x(&mut harness, 1.62, egui::Modifiers::NONE);
    let free = transform(&harness, "Cube").position.x;
    assert!(!is_multiple(free, 0.25), "without snapping: {free}");

    harness.state_mut().session.undo();
    harness.state_mut().session.snapping.on = true;
    harness.run();
    move_x(&mut harness, 1.62, egui::Modifiers::NONE);
    let moved = transform(&harness, "Cube").position;
    assert!(is_multiple(moved.x, 0.25) && moved.x > 0.0, "{moved}");
    assert_eq!((moved.y, moved.z), (0.0, 0.0));
}

#[test]
fn req_editor_141_ctrl_does_the_opposite_of_the_switch() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    move_x(&mut harness, 1.62, egui::Modifiers::COMMAND);
    let snapped = transform(&harness, "Cube").position.x;
    assert!(is_multiple(snapped, 0.25), "Ctrl snaps: {snapped}");

    harness.state_mut().session.undo();
    harness.state_mut().session.snapping.on = true;
    harness.run();
    move_x(&mut harness, 1.62, egui::Modifiers::COMMAND);
    let free = transform(&harness, "Cube").position.x;
    assert!(!is_multiple(free, 0.25), "Ctrl does not snap: {free}");
}

#[test]
fn req_editor_141_a_turn_snaps_to_whole_steps_of_the_angle() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    harness.state_mut().session.snapping.on = true;
    click_button(&mut harness, "Rotate tool");
    let on_ring = |angle: f32| Vec3::new(angle.sin(), 0.0, angle.cos()) * 1.2;
    let start = std::f32::consts::FRAC_PI_4;
    drag_in_scene(&mut harness, on_ring(start), on_ring(start + 0.5));

    let (axis, angle) = transform(&harness, "Cube").rotation.to_axis_angle();
    assert!(axis.y.abs() > 0.99, "around {axis}");
    assert!(
        is_multiple(angle.to_degrees(), 15.0),
        "{}°",
        angle.to_degrees()
    );
    assert!(angle > 0.2);
}

#[test]
fn req_editor_141_a_scale_snaps_to_whole_steps_and_the_steps_are_chosen() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_selected_cube(&dir);
    harness.state_mut().session.snapping.on = true;
    click_button(&mut harness, "Scale tool");
    click_button(&mut harness, "Snapping steps");
    click_button(&mut harness, "0.5");
    assert_eq!(harness.state().session.snapping.scale_step, 0.5);
    harness.key_press(egui::Key::Escape);
    harness.run();

    drag_in_scene(&mut harness, Vec3::X * 1.5, Vec3::X * 2.6);
    let scale = transform(&harness, "Cube").scale;
    assert!(is_multiple(scale.x - 1.0, 0.5) && scale.x > 1.0, "{scale}");
    assert_eq!((scale.y, scale.z), (1.0, 1.0));
}
