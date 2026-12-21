//! REQ-EDITOR-279: place a model or a selection at the first visible face.
use super::drop::{project_session, tile_centre};
use super::*;

#[test]
fn req_editor_279_drop_on_locked_wall_turns_once() {
    let dir = TempDir::new().expect("folder");
    let mut s = project_session(&dir);
    let doc = s.active_document_mut().expect("scene");
    let wall = doc.spawn_cube().into_entity();
    let id = wall.id;
    doc.add_entity(wall);
    s.set_locked(id, true);
    let mut h = harness(s);
    click_button(&mut h, "Surface alignment: Off");
    let from = tile_centre(&h, "robot.glb");
    let to = screen(&h, Vec3::Z * 0.5);
    drag(&mut h, from, to);
    let placed = transform(&h, "robot");
    assert_near(placed.position, Vec3::Z * 0.5, 0.001);
    assert_near(placed.rotation * Vec3::Y, Vec3::Z, 0.001);
    let s = &mut h.state_mut().session;
    assert!(s.undo());
    assert_eq!(s.active_document().expect("scene").entities.len(), 1);
    assert!(s.redo());
    assert_eq!(transform(&h, "robot").to_matrix(), placed.to_matrix());
}

#[test]
fn req_editor_279_2d_and_off_preserve_orientation() {
    for flat in [false, true] {
        let dir = TempDir::new().expect("folder");
        let mut s = project_session(&dir);
        if flat {
            assert!(s.set_2d(true));
        }
        let mut h = harness(s);
        if flat {
            click_button(&mut h, "Surface alignment: Off");
            h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
        }
        let target = Vec3::X;
        let from = tile_centre(&h, "robot.glb");
        let to = screen(&h, target);
        drag(&mut h, from, to);
        let placed = transform(&h, "robot");
        assert_near(placed.position, target, 0.001);
        assert_eq!(placed.rotation, Quat::IDENTITY);
    }
}

fn moving(dir: &TempDir) -> Shell {
    let mut s = session(
        dir,
        &[
            ("Lead", Transform::IDENTITY),
            ("Child", Transform::from_xyz(0., 0., 1.)),
            ("Follower", Transform::from_xyz(0., 2., 0.)),
            ("Wall", Transform::from_xyz(2., 0., 0.)),
        ],
    );
    let ids: Vec<_> = s
        .active_document()
        .expect("scene")
        .entities
        .iter()
        .map(|e| e.id)
        .collect();
    s.active_document_mut().expect("scene").entities[1].parent = Some(ids[0]);
    s.set_selection(ids[..3].to_vec());
    s.snapping.on = true;
    let mut h = harness(s);
    click_button(&mut h, "Surface alignment: Off");
    h
}

fn start_slide(h: &mut Shell) {
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    let from = screen(h, Vec3::X);
    h.hover_at(from);
    h.drag_at(from);
    h.run();
    h.hover_at(from + egui::vec2(12., 0.));
    h.run();
    assert!(h.state().session.is_dragging_transform());
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::COMMAND));
}

#[test]
fn req_editor_279_shift_latches_moves_roots_and_undoes_together() {
    let dir = TempDir::new().expect("dir");
    let mut h = moving(&dir);
    start_slide(&mut h);
    let at = Vec3::new(2.13, 0.18, 0.5);
    let to = screen(&h, at);
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
    let lead = transform(&h, "Lead");
    assert_near(lead.position, at, 0.001);
    assert_near(lead.rotation * Vec3::Y, Vec3::Z, 0.001);
    let other = transform(&h, "Follower");
    assert_near(other.position, at + Vec3::Y * 2., 0.001);
    assert_eq!(other.rotation, Quat::IDENTITY);
    assert_eq!(transform(&h, "Child").position, Vec3::Z);
    assert!(h.state_mut().session.undo());
    assert_eq!(transform(&h, "Lead").to_matrix(), glam::Mat4::IDENTITY);
    assert_eq!(transform(&h, "Follower").position, Vec3::Y * 2.);
    assert!(h.state_mut().session.redo());
    assert_eq!(transform(&h, "Lead").to_matrix(), lead.to_matrix());
}

#[test]
fn req_editor_279_escape_restores_the_group_and_self_is_not_a_surface() {
    let dir = TempDir::new().expect("dir");
    let mut h = moving(&dir);
    click_button(&mut h, "Local axes");
    start_slide(&mut h);
    let to = screen(&h, Vec3::ZERO);
    h.hover_at(to);
    h.run();
    assert_near(transform(&h, "Lead").position, Vec3::ZERO, 0.001);
    h.hover_at(screen(&h, Vec3::new(2., 0., 0.5)));
    h.run();
    assert!(transform(&h, "Lead").position.x > 1.);
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(transform(&h, "Lead").to_matrix(), glam::Mat4::IDENTITY);
    assert_eq!(transform(&h, "Follower").position, Vec3::Y * 2.);
    assert!(!h.state_mut().session.undo());
}

#[test]
fn req_editor_279_shift_does_not_change_rotate_or_scale() {
    let dir = TempDir::new().expect("folder");
    let mut h = shell_with_selected_cube(&dir);
    h.set_size(egui::vec2(1280., 720.));
    h.run();
    for choice in ["Off", "Up", "Front"] {
        let label = format!("Surface alignment: {choice}");
        let at = h.get_by_label(&label).rect().center();
        h.hover_at(at);
        h.run_steps(4);
        h.get_by_label_contains(&format!("{label}. Click to cycle"));
        click_button(&mut h, &label);
        h.hover_at(egui::pos2(5., 5.));
        h.run_steps(4);
    }
    click_button(&mut h, "Scale tool");
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    drag_in_scene(&mut h, Vec3::X * 1.5, Vec3::X * 2.25);
    assert!(transform(&h, "Cube").scale.x > 1.25);
    assert!(h.state_mut().session.undo());
    click_button(&mut h, "Rotate tool");
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    let ring = |a: f32| Vec3::new(a.sin(), 0., a.cos()) * 1.2;
    let a = std::f32::consts::FRAC_PI_4;
    drag_in_scene(&mut h, ring(a), ring(a + 0.5));
    let turn = transform(&h, "Cube");
    assert_eq!(turn.position, Vec3::ZERO);
    assert!(turn.rotation.to_axis_angle().1 > 0.2);
}

#[test]
fn req_editor_279_shift_move_ignores_snap_but_cannot_start_mid_drag() {
    let dir = TempDir::new().expect("folder");
    let mut h = moving(&dir);
    start_slide(&mut h);
    // Release Command as well as Shift. Snapping is now on, but must not round.
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    let target = Vec3::new(2.13, 0.18, 0.5);
    let at = screen(&h, target);
    h.hover_at(at);
    h.run();
    assert_near(transform(&h, "Lead").position, target, 0.001);
    h.drop_at(at);
    h.run();

    let mut h = shell_with_selected_cube(&dir);
    let from = screen(&h, Vec3::X);
    let to = screen(&h, Vec3::new(2., 0.4, 0.));
    h.hover_at(from);
    h.drag_at(from);
    h.run();
    h.hover_at(from.lerp(to, 0.4));
    h.run();
    assert!(h.state().session.is_dragging_transform());
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
    let at = transform(&h, "Cube").position;
    assert!(at.x > 0.1);
    assert_eq!((at.y, at.z), (0., 0.));
}

#[test]
fn req_editor_279_shift_in_2d_keeps_depth_and_axis() {
    let dir = TempDir::new().expect("folder");
    let at = Transform::from_xyz(0., 0., 2.);
    let mut h = super::two_d::shell_2d(&dir, &[("Card", at, super::two_d::card())]);
    let card = id(&h, "Card");
    h.state_mut().session.set_selection(vec![card]);
    click_button(&mut h, "Move tool");
    click_button(&mut h, "Surface alignment: Off");
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    drag_in_scene(&mut h, Vec3::new(1., 0., 2.), Vec3::new(2., 0.3, 2.));
    let moved = transform(&h, "Card");
    assert_near(moved.position, Vec3::new(1., 0., 2.), 0.03);
    assert_eq!(moved.rotation, Quat::IDENTITY);
}
