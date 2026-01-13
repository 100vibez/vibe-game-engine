//! Drag state management for gizmo operations.

use glam::{Quat, Vec2, Vec3};

use super::{GizmoAxis, GizmoMode};
use crate::picking::Ray;

/// State of an active gizmo drag operation.
#[derive(Debug, Clone)]
pub struct GizmoDragState {
    /// The axis being dragged.
    pub axis: GizmoAxis,
    /// The gizmo mode.
    pub mode: GizmoMode,
    /// The initial position of the entity when drag started.
    pub start_position: Vec3,
    /// The initial rotation of the entity when drag started.
    pub start_rotation: Quat,
    /// The initial scale of the entity when drag started.
    pub start_scale: Vec3,
    /// The initial mouse position in screen space.
    pub start_mouse: Vec2,
    /// The initial world position on the manipulation plane.
    pub start_world_point: Vec3,
}

impl GizmoDragState {
    /// Calculates a new position during translate drag.
    pub fn calculate_translate_delta(
        &self,
        ray: &Ray,
        camera_pos: Vec3,
        gizmo_position: Vec3,
    ) -> Option<Vec3> {
        if self.mode != GizmoMode::Translate {
            return None;
        }

        let axis_dir = self.axis.direction();

        // Create a plane that contains the axis and faces the camera
        let to_camera = (camera_pos - gizmo_position).normalize();
        let plane_normal = axis_dir.cross(to_camera).cross(axis_dir).normalize();

        if plane_normal.length_squared() < 0.001 {
            return None;
        }

        // Intersect ray with plane
        let plane_d = -plane_normal.dot(self.start_world_point);
        let denom = plane_normal.dot(ray.direction);

        if denom.abs() < 0.0001 {
            return None;
        }

        let t = -(plane_normal.dot(ray.origin) + plane_d) / denom;
        if t < 0.0 {
            return None;
        }

        let hit_point = ray.point_at(t);

        // Project the movement onto the axis
        let movement = hit_point - self.start_world_point;
        let axis_movement = movement.dot(axis_dir);

        Some(self.start_position + axis_dir * axis_movement)
    }

    /// Calculates a rotation delta during rotate drag.
    pub fn calculate_rotate_delta(
        &self,
        ray: &Ray,
        _camera_pos: Vec3,
        gizmo_position: Vec3,
    ) -> Option<Quat> {
        if self.mode != GizmoMode::Rotate {
            return None;
        }

        let axis = self.axis.direction();
        let plane_normal = axis;

        // Intersect ray with the rotation plane
        let plane_d = -plane_normal.dot(gizmo_position);
        let denom = plane_normal.dot(ray.direction);

        if denom.abs() < 0.0001 {
            return None;
        }

        let t = -(plane_normal.dot(ray.origin) + plane_d) / denom;
        if t < 0.0 {
            return None;
        }

        let hit_point = ray.point_at(t);

        // Calculate angle from start point to current point
        let start_dir = (self.start_world_point - gizmo_position).normalize();
        let current_dir = (hit_point - gizmo_position).normalize();

        // Avoid NaN from normalize of zero vector
        if start_dir.length_squared() < 0.001 || current_dir.length_squared() < 0.001 {
            return None;
        }

        // Calculate rotation angle
        let dot = start_dir.dot(current_dir).clamp(-1.0, 1.0);
        let angle = dot.acos();

        // Determine rotation direction using cross product
        let cross = start_dir.cross(current_dir);
        let sign = if cross.dot(axis) >= 0.0 { 1.0 } else { -1.0 };

        let rotation_delta = Quat::from_axis_angle(axis, angle * sign);
        Some(rotation_delta * self.start_rotation)
    }

    /// Calculates a scale delta during scale drag.
    pub fn calculate_scale_delta(
        &self,
        ray: &Ray,
        camera_pos: Vec3,
        gizmo_position: Vec3,
    ) -> Option<Vec3> {
        if self.mode != GizmoMode::Scale {
            return None;
        }

        let axis_dir = self.axis.direction();

        // Create a plane that contains the axis and faces the camera
        let to_camera = (camera_pos - gizmo_position).normalize();
        let plane_normal = axis_dir.cross(to_camera).cross(axis_dir).normalize();

        if plane_normal.length_squared() < 0.001 {
            return None;
        }

        // Intersect ray with plane
        let plane_d = -plane_normal.dot(self.start_world_point);
        let denom = plane_normal.dot(ray.direction);

        if denom.abs() < 0.0001 {
            return None;
        }

        let t = -(plane_normal.dot(ray.origin) + plane_d) / denom;
        if t < 0.0 {
            return None;
        }

        let hit_point = ray.point_at(t);

        // Calculate distance from gizmo center for scaling
        let start_dist = (self.start_world_point - gizmo_position).dot(axis_dir);
        let current_dist = (hit_point - gizmo_position).dot(axis_dir);

        if start_dist.abs() < 0.001 {
            return None;
        }

        let scale_factor = current_dist / start_dist;
        let scale_factor = scale_factor.clamp(0.1, 10.0); // Limit scale range

        // Apply scale only on the dragged axis
        let mut new_scale = self.start_scale;
        match self.axis {
            GizmoAxis::X => new_scale.x *= scale_factor,
            GizmoAxis::Y => new_scale.y *= scale_factor,
            GizmoAxis::Z => new_scale.z *= scale_factor,
            GizmoAxis::None => {}
        }

        Some(new_scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gizmo_drag_state_creation() {
        let state = GizmoDragState {
            axis: GizmoAxis::X,
            mode: GizmoMode::Translate,
            start_position: Vec3::new(1.0, 2.0, 3.0),
            start_rotation: Quat::IDENTITY,
            start_scale: Vec3::ONE,
            start_mouse: Vec2::new(100.0, 200.0),
            start_world_point: Vec3::new(1.5, 2.0, 3.0),
        };

        assert_eq!(state.axis, GizmoAxis::X);
        assert_eq!(state.mode, GizmoMode::Translate);
        assert_eq!(state.start_position, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_gizmo_drag_state_clone() {
        let state = GizmoDragState {
            axis: GizmoAxis::Y,
            mode: GizmoMode::Rotate,
            start_position: Vec3::ZERO,
            start_rotation: Quat::from_rotation_y(1.0),
            start_scale: Vec3::splat(2.0),
            start_mouse: Vec2::ZERO,
            start_world_point: Vec3::ZERO,
        };

        let cloned = state.clone();
        assert_eq!(cloned.axis, state.axis);
        assert_eq!(cloned.mode, state.mode);
    }
}
