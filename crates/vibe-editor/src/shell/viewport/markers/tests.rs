//! REQ-EDITOR-286. The two projections from the review, in picture-local points.
use super::*;
use crate::{session::GizmoMode, viewport::AxisView};
use egui::{pos2, vec2, Pos2, Rect};
use glam::Vec3;
use tempfile::TempDir;
use vibe_scene::SceneBuilderExt;

fn fixture(dir: &TempDir, scene: &str, target: Vec3) -> EditorSession {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../demo/project/Content/Scenes")
        .join(scene);
    let mut s = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    s.open_scene(&path);
    s.active_document().expect("demo scene");
    s.camera.target = target;
    s.camera.distance = 10.0;
    s.camera.orthographic = true;
    s.camera.look_along(AxisView::Front);
    s.gizmo_mode = GizmoMode::Select;
    s
}

fn picture() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(640.0, 360.0))
}

#[test]
fn req_editor_286_gate_order_and_pivot_for_every_tool() {
    let dir = TempDir::new().expect("temp dir");
    let mut s = fixture(&dir, "Courtyard.vscene", Vec3::new(0.0, 1.5, -16.25));
    let names = ["PassageLamp1Light", "Exit", "PassageLamp2Light"];
    let doc = s.active_document().expect("Courtyard");
    let id = |name: &str| {
        doc.entities
            .iter()
            .find(|e| e.name == name)
            .expect("fixture entity")
            .id
    };
    let ids = names.map(id);
    let gate = id("Gate");
    s.set_selection(vec![gate]);
    let v = View::new(picture(), &s);
    let mut link = MarkerLink::default();
    for m in markers(&v, &s, &link) {
        if !ids.contains(&m.drawn.entity) {
            s.set_hidden(m.drawn.entity, true);
        }
    }
    let frame = Frame::new(&v, &s, &mut link, &[]);
    let order: Vec<_> = frame.items.iter().map(|m| m.drawn.entity).collect();
    assert_eq!(order, ids);
    assert_eq!(frame.layout.badges.len(), 1);
    let badge = &frame.layout.badges[0];
    assert!(badge.rect.center().distance(pos2(320.0, 161.75)) < 0.1);
    assert!(frame.items[1].drawn.centre.distance(pos2(320.0, 180.0)) < 0.1);
    for tool in [GizmoMode::Translate, GizmoMode::Rotate, GizmoMode::Scale] {
        s.gizmo_mode = tool;
        let f = Frame::new(&v, &s, &mut link, &[]);
        assert_eq!(f.items.len(), 3);
        assert!(f.layout.badges.is_empty() && link.drawn.is_empty());
        assert!(under(badge.rect.center(), &s, &link).is_empty());
    }
}

#[test]
fn req_editor_286_room_lamp_fits_only_in_a_clear_gap() {
    let dir = TempDir::new().expect("temp dir");
    let mut s = fixture(&dir, "Room.vscene", Vec3::new(0.0, -1.03985, 0.6));
    let v = View::new(picture(), &s);
    let mut link = MarkerLink::default();
    let doc = s.active_document().expect("Room");
    let light = doc
        .entities
        .iter()
        .find(|e| e.name == "CeilingLampLight")
        .expect("lamp")
        .id;
    // With all groups shown, WallFront (y=47.9) connects the lamp to a stack.
    let all = Frame::new(&v, &s, &mut link, &[]);
    let index = all
        .items
        .iter()
        .position(|m| m.drawn.entity == light)
        .expect("ceiling light");
    assert!(all.layout.badges.iter().any(|b| b.members.contains(&index)));
    // Isolate the light for the gap check without changing the level.
    for m in all.items {
        if m.drawn.entity != light {
            s.set_hidden(m.drawn.entity, true);
        }
    }
    let left = Rect::from_min_max(pos2(8.0, 8.0), pos2(300.0, 40.0));
    let right = Rect::from_min_max(pos2(340.0, 8.0), pos2(632.0, 40.0));
    let p = pos2(320.0, 24.0);
    for (shift, fits) in [(0.0, true), (10.0, false), (-10.0, false), (0.0, true)] {
        let controls = [
            left.translate(vec2(shift, 0.0)),
            right.translate(vec2(shift, 0.0)),
        ];
        let f = Frame::new(&v, &s, &mut link, &controls);
        let lamp = f
            .items
            .iter()
            .find(|m| m.drawn.entity == light)
            .expect("candidate");
        assert!(lamp.drawn.centre.distance(p) < 0.1);
        assert_eq!(under(p, &s, &link).contains(&light), fits);
    }
}

#[test]
fn req_editor_286_edges_tangency_and_hit_only_painted_rings() {
    let dir = TempDir::new().expect("temp dir");
    let mut s = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    s.new_scene();
    s.gizmo_mode = GizmoMode::Select;
    let id = s.active_document_mut().expect("doc").spawn("Dot").build();
    s.camera.orthographic = true;
    s.camera.distance = 4.0;
    s.camera.target = Vec3::ZERO;
    s.camera.look_along(AxisView::Front);
    let mut link = MarkerLink::default();
    let v = View::new(picture(), &s);
    Frame::new(&v, &s, &mut link, &[]);
    let disc = link.drawn[0];
    let ring = disc.centre + vec2(disc.radius + 2.0, 0.0);
    assert!(under(ring, &s, &link).is_empty());
    s.set_selection(vec![id]);
    assert_eq!(under(ring, &s, &link), [id]);
    for normal in [
        vec2(1.0, 0.0),
        vec2(-1.0, 0.0),
        vec2(0.0, 1.0),
        vec2(0.0, -1.0),
    ] {
        let half = normal.dot(picture().size()).abs() / 2.0;
        for (inset, expected) in [(0.5, true), (0.0, false), (-0.5, false)] {
            let mut edge = disc;
            edge.centre = picture().center() + normal * (half + disc.radius - inset);
            assert_eq!(overlaps(picture(), &edge), expected);
        }
    }
}

#[test]
fn req_editor_286_a_pane_too_small_for_a_badge_keeps_the_candidates() {
    let dir = TempDir::new().expect("dir");
    let mut s = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    s.new_scene();
    s.gizmo_mode = GizmoMode::Select;
    let doc = s.active_document_mut().expect("scene");
    doc.spawn("A").build();
    doc.spawn("B").build();
    s.camera.target = Vec3::ZERO;
    let mut link = MarkerLink::default();
    for width in [39.0, 40.0] {
        let v = View::new(Rect::from_min_size(Pos2::ZERO, vec2(width, 28.0)), &s);
        let f = Frame::new(&v, &s, &mut link, &[]);
        assert_eq!(f.items.len(), 2);
        assert!(link.drawn.is_empty());
        assert_eq!(f.layout.badges.len(), usize::from(width >= 40.0));
    }
}
