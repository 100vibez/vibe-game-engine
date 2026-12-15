//! Ray picking and intersection helpers for gizmos.

use glam::Vec3;
use vibe_renderer::Ray;

use super::{GizmoAxis, GizmoMode};

/// Picks one of the handles of `axes` from a ray. Returns the axis and the world point on
/// that axis.
pub fn pick_axis(
    ray: &Ray,
    mode: GizmoMode,
    gizmo_position: Vec3,
    camera_distance: f32,
    axes: &[GizmoAxis],
) -> (GizmoAxis, Option<Vec3>) {
    // Scale gizmo size based on camera distance for constant screen size
    let gizmo_scale = camera_distance * 0.15;
    let pick_threshold = gizmo_scale * 0.15; // Hit threshold

    match mode {
        GizmoMode::Select => (GizmoAxis::None, None), // Select mode doesn't have gizmo axes
        GizmoMode::Translate => {
            pick_translate_axis(ray, gizmo_position, (gizmo_scale, pick_threshold), axes)
        }
        GizmoMode::Rotate => {
            pick_rotate_axis(ray, gizmo_position, (gizmo_scale, pick_threshold), axes)
        }
        GizmoMode::Scale => {
            pick_scale_axis(ray, gizmo_position, (gizmo_scale, pick_threshold), axes)
        }
    }
}

/// Picks an axis for translate gizmo (arrow picking).
fn pick_translate_axis(
    ray: &Ray,
    gizmo_position: Vec3,
    (gizmo_scale, threshold): (f32, f32),
    axes: &[GizmoAxis],
) -> (GizmoAxis, Option<Vec3>) {
    let arrow_length = gizmo_scale;
    let mut best_axis = GizmoAxis::None;
    let mut best_distance = f32::MAX;
    let mut best_point = None;

    for &axis in axes {
        let axis_dir = axis.direction();
        let axis_start = gizmo_position;
        let axis_end = gizmo_position + axis_dir * arrow_length;

        if let Some((t, point)) = ray_cylinder_intersection(ray, axis_start, axis_end, threshold) {
            if t < best_distance && t >= 0.0 {
                best_distance = t;
                best_axis = axis;
                best_point = Some(point);
            }
        }
    }

    (best_axis, best_point)
}

/// Picks an axis for rotate gizmo (circle/torus picking).
fn pick_rotate_axis(
    ray: &Ray,
    gizmo_position: Vec3,
    (gizmo_scale, threshold): (f32, f32),
    axes: &[GizmoAxis],
) -> (GizmoAxis, Option<Vec3>) {
    let ring_radius = gizmo_scale * 0.8;
    let mut best_axis = GizmoAxis::None;
    let mut best_distance = f32::MAX;
    let mut best_point = None;

    for &axis in axes {
        let normal = axis.direction();

        if let Some((t, point)) =
            ray_torus_intersection(ray, gizmo_position, normal, ring_radius, threshold)
        {
            if t < best_distance && t >= 0.0 {
                best_distance = t;
                best_axis = axis;
                best_point = Some(point);
            }
        }
    }

    (best_axis, best_point)
}

/// Picks an axis for scale gizmo (box at end of axis).
fn pick_scale_axis(
    ray: &Ray,
    gizmo_position: Vec3,
    (gizmo_scale, threshold): (f32, f32),
    axes: &[GizmoAxis],
) -> (GizmoAxis, Option<Vec3>) {
    let axis_length = gizmo_scale;
    let box_size = gizmo_scale * 0.15;
    let mut best_axis = GizmoAxis::None;
    let mut best_distance = f32::MAX;
    let mut best_point = None;

    for &axis in axes {
        let axis_dir = axis.direction();
        let box_center = gizmo_position + axis_dir * axis_length;

        if let Some((t, point)) = ray_box_intersection(ray, box_center, Vec3::splat(box_size)) {
            if t < best_distance && t >= 0.0 {
                best_distance = t;
                best_axis = axis;
                best_point = Some(point);
            }
        }

        // Also check the axis line itself
        let axis_start = gizmo_position;
        let axis_end = box_center;

        if let Some((t, point)) =
            ray_cylinder_intersection(ray, axis_start, axis_end, threshold * 0.5)
        {
            if t < best_distance && t >= 0.0 {
                best_distance = t;
                best_axis = axis;
                best_point = Some(point);
            }
        }
    }

    (best_axis, best_point)
}

// ============================================================================
// Intersection helpers
// ============================================================================

/// Tests ray intersection with a cylinder (for arrow picking).
/// Returns the distance along the ray and the hit point.
pub(crate) fn ray_cylinder_intersection(
    ray: &Ray,
    p0: Vec3,
    p1: Vec3,
    radius: f32,
) -> Option<(f32, Vec3)> {
    let axis = p1 - p0;
    let axis_length = axis.length();
    if axis_length < 0.0001 {
        return None;
    }
    let axis_norm = axis / axis_length;

    let oc = ray.origin - p0;

    // Project ray direction and origin offset onto plane perpendicular to axis
    let d_perp = ray.direction - axis_norm * ray.direction.dot(axis_norm);
    let oc_perp = oc - axis_norm * oc.dot(axis_norm);

    let a = d_perp.length_squared();
    let b = 2.0 * oc_perp.dot(d_perp);
    let c = oc_perp.length_squared() - radius * radius;

    // Handle degenerate case: ray parallel to cylinder axis
    if a < 0.0001 {
        // Ray is parallel to axis - check if it's inside the cylinder radius
        if c > 0.0 {
            return None; // Ray is outside the cylinder
        }
        // Ray passes through cylinder interior
        // Find where ray enters/exits the cylinder's length
        let t_start = -oc.dot(axis_norm) / ray.direction.dot(axis_norm);
        let t_end = t_start + axis_length / ray.direction.dot(axis_norm);
        let t = t_start.min(t_end).max(0.0);
        if t >= 0.0 {
            let hit = ray.point_at(t);
            let proj = (hit - p0).dot(axis_norm);
            if proj >= 0.0 && proj <= axis_length {
                return Some((t, hit));
            }
        }
        return None;
    }

    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return None;
    }

    let sqrt_disc = discriminant.sqrt();
    let t1 = (-b - sqrt_disc) / (2.0 * a);
    let t2 = (-b + sqrt_disc) / (2.0 * a);

    for t in [t1, t2] {
        if t < 0.0 {
            continue;
        }

        let hit = ray.point_at(t);
        let proj = (hit - p0).dot(axis_norm);

        if proj >= 0.0 && proj <= axis_length {
            return Some((t, hit));
        }
    }

    None
}

/// Tests ray intersection with a torus (for rotation ring picking).
/// Simplified to a ring intersection on a plane.
pub(crate) fn ray_torus_intersection(
    ray: &Ray,
    center: Vec3,
    normal: Vec3,
    major_radius: f32,
    minor_radius: f32,
) -> Option<(f32, Vec3)> {
    // Intersect ray with the plane containing the ring
    let plane_d = -normal.dot(center);
    let denom = normal.dot(ray.direction);

    if denom.abs() < 0.0001 {
        return None;
    }

    let t = -(normal.dot(ray.origin) + plane_d) / denom;
    if t < 0.0 {
        return None;
    }

    let hit = ray.point_at(t);
    let to_hit = hit - center;

    // Distance from center on the plane
    let dist_from_center = to_hit.length();

    // Check if hit is within the ring (major_radius +/- minor_radius)
    if (dist_from_center - major_radius).abs() <= minor_radius {
        return Some((t, hit));
    }

    None
}

/// Tests ray intersection with an axis-aligned box.
pub(crate) fn ray_box_intersection(
    ray: &Ray,
    center: Vec3,
    half_extents: Vec3,
) -> Option<(f32, Vec3)> {
    let min = center - half_extents;
    let max = center + half_extents;

    let mut t_min = f32::NEG_INFINITY;
    let mut t_max = f32::INFINITY;

    for i in 0..3 {
        let origin = [ray.origin.x, ray.origin.y, ray.origin.z][i];
        let dir = [ray.direction.x, ray.direction.y, ray.direction.z][i];
        let box_min = [min.x, min.y, min.z][i];
        let box_max = [max.x, max.y, max.z][i];

        if dir.abs() > f32::EPSILON {
            let t1 = (box_min - origin) / dir;
            let t2 = (box_max - origin) / dir;
            let t_near = t1.min(t2);
            let t_far = t1.max(t2);
            t_min = t_min.max(t_near);
            t_max = t_max.min(t_far);
        } else if origin < box_min || origin > box_max {
            return None;
        }
    }

    if t_max >= t_min && t_max >= 0.0 {
        let t = if t_min >= 0.0 { t_min } else { t_max };
        Some((t, ray.point_at(t)))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // Ray-cylinder intersection tests
    // =========================================================================

    #[test]
    fn test_ray_cylinder_intersection_hit() {
        // Ray slightly above the X axis, pointing at the cylinder
        let ray = Ray::new(Vec3::new(-5.0, 0.05, 0.0), Vec3::X);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.1);
        assert!(result.is_some());

        let (t, hit_point) = result.unwrap();
        assert!(t > 0.0);
        assert!(hit_point.x >= 0.0 && hit_point.x <= 1.0);
    }

    #[test]
    fn test_ray_cylinder_intersection_miss() {
        // Ray parallel but outside cylinder radius
        let ray = Ray::new(Vec3::new(-5.0, 0.5, 0.0), Vec3::X);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.1);
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_cylinder_intersection_behind() {
        // Ray pointing away from cylinder
        let ray = Ray::new(Vec3::new(-5.0, 0.05, 0.0), Vec3::NEG_X);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.1);
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_cylinder_intersection_y_axis() {
        // Ray hitting a vertical cylinder (Y axis)
        let ray = Ray::new(Vec3::new(0.05, -5.0, 0.0), Vec3::Y);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0), 0.1);
        assert!(result.is_some());
    }

    #[test]
    fn test_ray_cylinder_intersection_z_axis() {
        // Ray hitting a Z-aligned cylinder
        let ray = Ray::new(Vec3::new(0.05, 0.0, -5.0), Vec3::Z);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), 0.1);
        assert!(result.is_some());
    }

    #[test]
    fn test_ray_cylinder_intersection_degenerate() {
        // Zero-length cylinder
        let ray = Ray::new(Vec3::new(-5.0, 0.0, 0.0), Vec3::X);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::ZERO, 0.1);
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_cylinder_intersection_past_end() {
        // Ray hits infinite cylinder but outside finite segment
        let ray = Ray::new(Vec3::new(2.0, 0.05, 0.0), Vec3::NEG_X);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.1);
        // Should hit the cylinder between 0 and 1
        assert!(result.is_some());
    }

    // =========================================================================
    // Ray-torus intersection tests
    // =========================================================================

    #[test]
    fn test_ray_torus_intersection_hit() {
        // Ray hitting a rotation ring in the XY plane (Z normal)
        let ray = Ray::new(Vec3::new(0.8, 0.0, 5.0), Vec3::NEG_Z);
        let result = ray_torus_intersection(&ray, Vec3::ZERO, Vec3::Z, 0.8, 0.1);
        assert!(result.is_some());
    }

    #[test]
    fn test_ray_torus_intersection_miss_center() {
        // Ray through center of ring (inside hole)
        let ray = Ray::new(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z);
        let result = ray_torus_intersection(&ray, Vec3::ZERO, Vec3::Z, 0.8, 0.1);
        assert!(result.is_none()); // Hits center, not ring
    }

    #[test]
    fn test_ray_torus_intersection_miss_outside() {
        // Ray outside the ring
        let ray = Ray::new(Vec3::new(2.0, 0.0, 5.0), Vec3::NEG_Z);
        let result = ray_torus_intersection(&ray, Vec3::ZERO, Vec3::Z, 0.8, 0.1);
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_torus_intersection_parallel() {
        // Ray parallel to ring plane
        let ray = Ray::new(Vec3::new(0.8, 0.0, 0.0), Vec3::X);
        let result = ray_torus_intersection(&ray, Vec3::ZERO, Vec3::Z, 0.8, 0.1);
        assert!(result.is_none());
    }

    // =========================================================================
    // Ray-box intersection tests
    // =========================================================================

    #[test]
    fn test_ray_box_intersection_hit() {
        let ray = Ray::new(Vec3::new(-5.0, 0.0, 0.0), Vec3::X);
        let result = ray_box_intersection(&ray, Vec3::ZERO, Vec3::splat(0.5));
        assert!(result.is_some());

        let (t, hit_point) = result.unwrap();
        assert!(t > 0.0);
        assert!((hit_point.x - (-0.5)).abs() < 0.001); // Should hit left face
    }

    #[test]
    fn test_ray_box_intersection_miss() {
        let ray = Ray::new(Vec3::new(-5.0, 2.0, 0.0), Vec3::X);
        let result = ray_box_intersection(&ray, Vec3::ZERO, Vec3::splat(0.5));
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_box_intersection_behind() {
        let ray = Ray::new(Vec3::new(-5.0, 0.0, 0.0), Vec3::NEG_X);
        let result = ray_box_intersection(&ray, Vec3::ZERO, Vec3::splat(0.5));
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_box_intersection_from_inside() {
        // Ray starting inside the box
        let ray = Ray::new(Vec3::ZERO, Vec3::X);
        let result = ray_box_intersection(&ray, Vec3::ZERO, Vec3::splat(0.5));
        assert!(result.is_some());

        let (t, hit_point) = result.unwrap();
        assert!(t > 0.0);
        assert!((hit_point.x - 0.5).abs() < 0.001); // Exits through right face
    }

    #[test]
    fn test_ray_box_intersection_corner() {
        // Ray hitting corner area
        let ray = Ray::new(Vec3::new(-5.0, 0.4, 0.4), Vec3::X);
        let result = ray_box_intersection(&ray, Vec3::ZERO, Vec3::splat(0.5));
        assert!(result.is_some());
    }

    #[test]
    fn test_ray_box_intersection_offset_center() {
        // Box not at origin
        let ray = Ray::new(Vec3::new(-5.0, 5.0, 5.0), Vec3::X);
        let result = ray_box_intersection(&ray, Vec3::new(0.0, 5.0, 5.0), Vec3::splat(0.5));
        assert!(result.is_some());
    }
}
