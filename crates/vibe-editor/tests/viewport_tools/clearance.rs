//! REQ-EDITOR-286. Place markers on the actual controls reported by the shell.
use super::*;
use egui::{vec2, Key, Pos2};
use vibe_editor::session::PictureReport;
use vibe_editor::viewport::AxisView;

fn front(dir: &TempDir) -> Shell {
    let mut scene = session(dir, &[]);
    let doc = scene.active_document_mut().expect("scene");
    doc.spawn("Dot").build();
    scene.gizmo_mode = GizmoMode::Select;
    scene.camera.orthographic = true;
    scene.camera.look_along(AxisView::Front);
    harness(scene)
}

fn place(h: &mut Shell, at: Pos2) {
    let pane = h.state().viewport.rect;
    let local = at - pane.min;
    let camera = &h.state().session.camera;
    let view = camera.view(glam::Vec2::new(pane.width(), pane.height()));
    let ray = view.ray(glam::Vec2::new(local.x, local.y));
    let point = ray.meets_plane(Vec3::ZERO, Vec3::Z).expect("front");
    let entity = id(h, "Dot");
    let doc = h.state_mut().session.active_document_mut().expect("scene");
    doc.get_entity_mut(entity).expect("dot").transform.position = point;
    h.run_steps(2);
    assert!(at.distance(screen(h, point)) < 0.1);
}

fn under_control(h: &mut Shell, label: &str) {
    let point = h.get_by_label(label).rect().center();
    let pane = h.state().viewport.rect;
    assert!(
        pane.shrink(17.0).contains(point),
        "{label} would fit except for the control"
    );
    place(h, point);
    assert!(h.state().viewport.markers.drawn.is_empty(), "{label}");
    h.key_press(Key::F8);
    h.run_steps(4);
    h.get_by_label_contains("Dot · Empty");
    h.key_press(Key::Escape);
    h.run_steps(3);
}

#[test]
fn req_editor_286_real_toolbar_gap_folded_button_and_axis() {
    let dir = TempDir::new().expect("dir");
    let mut h = front(&dir);
    h.set_size(vec2(1660.0, 920.0));
    h.run();
    under_control(&mut h, "Move tool");
    under_control(&mut h, "Projection");
    under_control(&mut h, "Switch perspective and orthographic");
    let left = h.get_by_label("Focus on selection").rect();
    let right = h.get_by_label("View mode").rect();
    let gap = Pos2::new(f32::midpoint(left.right(), right.left()), left.center().y);
    place(&mut h, gap);
    assert_eq!(h.state().viewport.markers.drawn.len(), 1);
    h.set_size(vec2(900.0, 700.0));
    h.run();
    under_control(&mut h, "View");
}

#[test]
fn req_editor_286_real_statistics_and_message_panels() {
    let dir = TempDir::new().expect("dir");
    let mut h = front(&dir);
    h.state_mut().session.show_stats = true;
    h.run_steps(2);
    under_control(&mut h, "-- fps");
    h.state_mut().session.show_stats = false;
    h.state_mut().session.report_picture(PictureReport {
        left_out: vec![Uuid::new_v4(), Uuid::new_v4()],
        ..Default::default()
    });
    h.run();
    under_control(&mut h, "2 entities are not drawn");
}

#[test]
fn req_editor_286_real_move_handle_blocks_badge_and_keeps_drag() {
    let dir = TempDir::new().expect("dir");
    let mut h = front(&dir);
    let s = &mut h.state_mut().session;
    let doc = s.active_document_mut().expect("scene");
    doc.spawn("Second").build();
    let cube = doc.spawn_cube().position(-1.0, 0.0, 0.0).build();
    s.set_selection(vec![cube]);
    h.run();
    h.get_by_label("2 viewport markers");
    h.state_mut().session.gizmo_mode = GizmoMode::Translate;
    h.run();
    assert!(h.query_by_label("2 viewport markers").is_none());
    drag_in_scene(&mut h, -Vec3::X * 0.5, Vec3::X * 0.6);
    assert_eq!(selection(&h), [cube]);
    assert!(h.query_by_label_contains("Viewport markers (").is_none());
    let doc = h.state().session.active_document().expect("scene");
    assert!(doc.get_entity(cube).expect("cube").transform.position.x > 0.0);
}

#[test]
fn req_editor_286_the_toolbar_paints_over_a_crossing_handle() {
    let dir = TempDir::new().expect("dir");
    let mut h = front(&dir);
    let at = h.get_by_label("Move tool").rect().center();
    place(&mut h, at);
    let dot = id(&h, "Dot");
    h.state_mut().session.set_selection(vec![dot]);
    h.state_mut().session.gizmo_mode = GizmoMode::Translate;
    h.run();
    let shapes = &h.output().shapes;
    let handle = shapes
        .iter()
        .position(|s| {
            matches!(&s.shape,egui::Shape::LineSegment{points,stroke}
        if points[0].distance(at)<1.0 && stroke.width==2.5)
        })
        .expect("handle");
    let button = shapes
        .iter()
        .rposition(|s| {
            matches!(&s.shape,egui::Shape::Rect(r)
        if r.rect.center().distance(at)<1.0 && r.fill.a()>0)
        })
        .expect("active tool");
    assert!(handle < button, "button painted before handle");
}

#[test]
fn req_editor_286_badge_regains_focus_and_context_uses_the_row() {
    let dir = TempDir::new().expect("dir");
    let mut h = front(&dir);
    h.state_mut()
        .session
        .active_document_mut()
        .expect("doc")
        .spawn("Pair")
        .build();
    h.run();
    click_in_scene(&mut h, Vec3::ZERO, egui::Modifiers::NONE);
    h.key_press(Key::Escape);
    h.run();
    assert!(h
        .get_by_label("2 viewport markers")
        .accesskit_node()
        .is_focused());
    h.key_press(Key::Enter);
    h.run();
    let row = h.get_by_label_contains("Dot · Empty").rect().center();
    menu::right_click_at(&mut h, row);
    assert_eq!(selection(&h), [id(&h, "Dot")]);
    h.get_by_label("Reset Camera");
}

#[test]
fn req_editor_286_command_click_toggles_a_row_and_closes() {
    let dir = TempDir::new().expect("dir");
    let mut h = front(&dir);
    let dot = id(&h, "Dot");
    h.state_mut().session.set_selection(vec![dot]);
    h.key_press(Key::F8);
    h.run();
    let row = h.get_by_label_contains("Dot · Empty").rect().center();
    click_at(&mut h, row, egui::Modifiers::COMMAND);
    assert!(selection(&h).is_empty());
    assert!(h.query_by_label_contains("Viewport markers (").is_none());
}
