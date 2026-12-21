//! Collision geometry is an editor overlay, independent of picking and mesh selection.
use super::View;
use crate::session::{EditorSession, WireStatus};
use glam::Vec3;

pub(super) fn paint(painter: &egui::Painter, view: &View, session: &mut EditorSession) {
    if session.camera.two_d {
        return;
    }
    if session.prepare_collider_previews() {
        painter
            .ctx()
            .request_repaint_after(std::time::Duration::from_millis(50));
    }
    for preview in session
        .collider_previews()
        .iter()
        .filter(|preview| preview.shown)
    {
        let WireStatus::Ready(edges) = &preview.status else {
            continue;
        };
        let lines: Vec<_> = edges
            .iter()
            .filter_map(|edge| {
                let [a, b] = edge.map(|p| preview.pose.transform_point3(p));
                segment(view, a, b)
            })
            .collect();
        // The dark rim and the white core keep the line visible against light and dark
        // surfaces. Paint all rims first so adjacent edges do not erase each other's core.
        for points in &lines {
            painter.line_segment(*points, (3., egui::Color32::BLACK));
        }
        for points in lines {
            painter.line_segment(points, (1., egui::Color32::WHITE));
        }
    }
}

/// Clip a line that crosses the camera's near plane before projecting it. The painter
/// clips the resulting segment to the picture.
fn segment(view: &View, a: Vec3, b: Vec3) -> Option<[egui::Pos2; 2]> {
    match (view.project(a), view.project(b)) {
        (Some(a), Some(b)) => Some([a, b]),
        (Some(at), None) => Some([at, near(view, a, b)?]),
        (None, Some(at)) => Some([near(view, b, a)?, at]),
        (None, None) => None,
    }
}

fn near(view: &View, mut inside: Vec3, mut outside: Vec3) -> Option<egui::Pos2> {
    for _ in 0..24 {
        let middle = inside.lerp(outside, 0.5);
        if view.project(middle).is_some() {
            inside = middle;
        } else {
            outside = middle;
        }
    }
    view.project(inside)
}
