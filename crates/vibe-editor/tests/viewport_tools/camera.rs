//! The camera that flies (REQ-EDITOR-142), the axis gizmo (REQ-EDITOR-143) and the projection
//! (REQ-EDITOR-144).

use vibe_editor::viewport::AxisView;

use super::*;

/// Presses or releases the right button at `pos`.
fn right_button(harness: &mut Shell, pos: egui::Pos2, pressed: bool) {
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    // While the button is held the camera may fly, so the editor keeps drawing.
    harness.run_steps(2);
}

fn camera(harness: &Shell) -> vibe_editor::viewport::OrbitCamera {
    harness.state().session.camera.clone()
}

#[test]
fn req_editor_142_the_right_button_turns_the_camera_where_it_stands() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    let centre = harness.state().viewport.rect.center();
    let before = camera(&harness);
    harness.hover_at(centre);
    right_button(&mut harness, centre, true);
    for step in 1..=4 {
        harness.hover_at(centre + egui::vec2(20.0 * step as f32, 0.0));
        harness.step();
    }
    right_button(&mut harness, centre + egui::vec2(80.0, 0.0), false);
    let after = camera(&harness);
    assert!(after.eye().distance(before.eye()) < 1e-3, "it stands");
    assert!(after.forward().dot(before.right()) > 0.0, "it turns right");
    assert!(harness.query_by_label("Reset Camera").is_none(), "no menu");
}

#[test]
fn req_editor_142_keys_fly_the_camera_and_the_wheel_changes_the_speed() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    let centre = harness.state().viewport.rect.center();
    let before = camera(&harness);
    harness.hover_at(centre);
    right_button(&mut harness, centre, true);
    harness.event(egui::Event::Key {
        key: egui::Key::W,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    for _ in 0..4 {
        harness.step();
    }
    let flown = camera(&harness);
    let moved = flown.eye() - before.eye();
    assert!(moved.dot(before.forward()) > 0.1, "forward by {moved}");
    assert_eq!(harness.state().session.gizmo_mode, GizmoMode::Translate);

    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 1.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..10 {
        harness.step();
    }
    let sped = camera(&harness);
    assert!(
        sped.speed > before.speed,
        "{} -> {}",
        before.speed,
        sped.speed
    );
    assert!((sped.distance - before.distance).abs() < 1e-4, "no zoom");
    right_button(&mut harness, centre, false);
}

#[test]
fn req_editor_142_the_speed_is_chosen_in_its_menu() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    assert!(harness.query_by_label("4 m/s").is_none());
    click_button(&mut harness, "Camera speed");
    click_button(&mut harness, "16");
    assert_eq!(camera(&harness).speed, 16.0);
}

#[test]
fn req_editor_143_a_click_on_an_axis_looks_along_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    let target = camera(&harness).target;
    for (name, side) in [
        ("Top view", Vec3::Y),
        ("Right view", Vec3::X),
        ("Front view", Vec3::Z),
        ("Bottom view", Vec3::NEG_Y),
    ] {
        click_button(&mut harness, name);
        let camera = camera(&harness);
        assert!(camera.forward().abs_diff_eq(-side, 1e-4), "{name}");
        assert_eq!(camera.target, target);
    }
}

#[test]
fn req_editor_143_the_centre_switches_the_projection_and_a_drag_orbits() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    click_button(&mut harness, "Switch perspective and orthographic");
    assert!(camera(&harness).orthographic);
    click_button(&mut harness, "Switch perspective and orthographic");
    assert!(!camera(&harness).orthographic);

    let centre = harness
        .get_by_label("Switch perspective and orthographic")
        .rect();
    let from = centre.center() + egui::vec2(-30.0, 0.0);
    let yaw = camera(&harness).yaw;
    drag(&mut harness, from, from + egui::vec2(0.0, 25.0));
    drag(&mut harness, from, from + egui::vec2(-25.0, 0.0));
    assert!((camera(&harness).yaw - yaw).abs() > 0.1, "it orbits");
}

#[test]
fn req_editor_144_the_projection_menu_chooses_the_views() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    assert!(harness.query_by_label("Perspective").is_none());
    click_button(&mut harness, "Projection");
    click_button(&mut harness, "Front");
    let front = camera(&harness);
    assert!(front.orthographic);
    assert_eq!(front.axis_view(), Some(AxisView::Front));
    click_button(&mut harness, "Projection");
    click_button(&mut harness, "Perspective");
    assert!(!camera(&harness).orthographic);
}

#[test]
fn req_editor_144_selection_and_the_gizmo_work_in_an_orthographic_view() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir, &[("Cube", Transform::IDENTITY)]);
    session.camera.orthographic = true;
    session.camera.look_along(AxisView::Front);
    let mut harness = harness(session);
    click_in_scene(&mut harness, Vec3::ZERO, egui::Modifiers::NONE);
    assert_eq!(selection(&harness), [id(&harness, "Cube")]);

    drag_in_scene(&mut harness, Vec3::X * 1.0, Vec3::X * 2.0);
    let moved = transform(&harness, "Cube").position;
    assert!((moved.x - 1.0).abs() < 0.3, "{moved}");
    assert_eq!((moved.y, moved.z), (0.0, 0.0));
}
