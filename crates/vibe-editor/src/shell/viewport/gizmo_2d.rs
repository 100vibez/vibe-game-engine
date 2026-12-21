//! The gizmo of the 2D mode (REQ-EDITOR-148): the arrows or the boxes of X and Y and a square
//! in the middle that moves in the plane or scales X and Y together, or the ring around Z.
//! The handles that would point at the camera are left out. Z, the depth, is not changed.

use glam::{Mat4, Vec3};
use vibe_core::Transform;
use vibe_renderer::Ray;

use crate::gizmo::{snap_move, snap_scale, GizmoAxis, GizmoDragState, GizmoMode, Snapping};

use super::View;

/// Half the side of the square in the middle, in points.
const CENTRE_HALF_SIZE: f32 = 7.0;
/// The smallest and the largest factor of one drag of the scale, as for the handles of one
/// axis.
const MIN_FACTOR: f32 = 0.1;
const MAX_FACTOR: f32 = 10.0;

/// The handles of the tool `mode` along axes: all three in 3D, those of the plane in 2D.
pub(super) fn axes(mode: GizmoMode, two_d: bool) -> &'static [GizmoAxis] {
    match (two_d, mode) {
        (false, _) => &[GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z],
        (true, GizmoMode::Rotate) => &[GizmoAxis::Z],
        (true, _) => &[GizmoAxis::X, GizmoAxis::Y],
    }
}

/// Whether the tool `mode` has the square in the middle in the 2D mode.
pub(super) fn has_centre(mode: GizmoMode, two_d: bool) -> bool {
    two_d && matches!(mode, GizmoMode::Translate | GizmoMode::Scale)
}

/// Painted bounds including the half stroke on the outside.
pub(super) fn square(centre: egui::Pos2) -> egui::Rect {
    egui::Rect::from_center_size(centre, egui::Vec2::splat(2.0 * CENTRE_HALF_SIZE + 1.5))
}

/// The square in the middle, when `point` of the pane is on it, and the point of the plane
/// of the gizmo at `position` under it.
pub(super) fn centre_hit(
    view: &View,
    position: Vec3,
    point: egui::Pos2,
) -> Option<(GizmoAxis, Option<Vec3>)> {
    let centre = view.project(position)?;
    let square = egui::Rect::from_center_size(centre, egui::Vec2::splat(2.0 * CENTRE_HALF_SIZE));
    let on = square.contains(point);
    on.then(|| (GizmoAxis::Plane, on_plane(&view.ray(point), position.z)))
}

/// Draws the square in the middle.
pub(super) fn paint_centre(painter: &egui::Painter, centre: egui::Pos2, colour: egui::Color32) {
    let square = egui::Rect::from_center_size(centre, egui::Vec2::splat(2.0 * CENTRE_HALF_SIZE));
    painter.rect_filled(square, 1.0, colour.gamma_multiply(0.45));
    let stroke = egui::Stroke::new(1.5, colour);
    painter.rect_stroke(square, 1.0, stroke, egui::StrokeKind::Middle);
}

/// Where `ray` meets the plane Z = `depth`.
fn on_plane(ray: &Ray, depth: f32) -> Option<Vec3> {
    if ray.direction.z.abs() <= f32::EPSILON {
        return None;
    }
    let distance = (depth - ray.origin.z) / ray.direction.z;
    (distance >= 0.0).then(|| ray.point_at(distance))
}

/// The transform of a drag of the square in the middle: moved in the plane by as much as the
/// pointer, or scaled in X and Y, up and to the right larger: a drag by `size`, the length of
/// a handle, to the right doubles the scale. In whole steps with `steps` (REQ-EDITOR-141).
pub(super) fn follow_centre(
    state: &GizmoDragState,
    (ray, size): (&Ray, f32),
    (start, parent): (Transform, Mat4),
    steps: Option<Snapping>,
) -> Option<Transform> {
    let at = state.start_position;
    let grabbed = state.start_world_point;
    let point = on_plane(ray, grabbed.z)?;
    match state.mode {
        GizmoMode::Translate => {
            let mut world = at + (point - grabbed).with_z(0.0);
            if let Some(steps) = steps {
                for axis in [Vec3::X, Vec3::Y] {
                    world = snap_move(at, world, axis, steps.move_step, true);
                }
            }
            let position = parent.inverse().transform_point3(world);
            Some(Transform { position, ..start })
        }
        GizmoMode::Scale => {
            let moved = point - grabbed;
            let factor = (1.0 + (moved.x + moved.y) / size).clamp(MIN_FACTOR, MAX_FACTOR);
            let mut scale = start.scale * Vec3::new(factor, factor, 1.0);
            if let Some(steps) = steps {
                scale = snap_scale(start.scale, scale, steps.scale_step);
            }
            Some(Transform { scale, ..start })
        }
        GizmoMode::Rotate | GizmoMode::Select => None,
    }
}
