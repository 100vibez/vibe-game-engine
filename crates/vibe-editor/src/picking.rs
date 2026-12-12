//! Entity picking and selection in the 3D viewport.
//!
//! This module provides ray-based picking for selecting entities in the editor viewport.
//! It includes:
//! - [`Ray`]: A 3D ray with origin and direction
//! - [`screen_to_ray`]: Converts screen coordinates to a world-space ray
//! - [`ray_aabb_intersection`]: Tests ray intersection with axis-aligned bounding boxes

use glam::{Mat4, Vec3, Vec4, Vec4Swizzles};

/// A 3D ray defined by an origin point and a direction vector.
#[derive(Debug, Clone, Copy)]
pub struct Ray {
    /// The origin point of the ray in world space.
    pub origin: Vec3,

    /// The normalized direction of the ray.
    pub direction: Vec3,
}

impl Ray {
    /// Creates a new ray with the given origin and direction.
    ///
    /// The direction will be normalized.
    pub fn new(origin: Vec3, direction: Vec3) -> Self {
        Self {
            origin,
            direction: direction.normalize(),
        }
    }

    /// Returns a point along the ray at the given distance from the origin.
    pub fn point_at(&self, t: f32) -> Vec3 {
        self.origin + self.direction * t
    }
}

/// An axis-aligned bounding box (AABB).
#[derive(Debug, Clone, Copy)]
pub struct Aabb {
    /// Minimum corner of the bounding box.
    pub min: Vec3,

    /// Maximum corner of the bounding box.
    pub max: Vec3,
}

impl Aabb {
    /// Creates a unit cube AABB centered at the origin.
    pub fn unit_cube() -> Self {
        Self {
            min: Vec3::splat(-0.5),
            max: Vec3::splat(0.5),
        }
    }

    /// The ball around the box after the transform `place`, as its centre and its radius.
    pub fn sphere(&self, place: Mat4) -> (Vec3, f32) {
        let centre = (self.min + self.max) / 2.0;
        let half = (self.max - self.min) / 2.0;
        let sign = |corner: u32, bit: u32| if corner & bit == 0 { -1.0 } else { 1.0 };
        let radius = (0..8)
            .map(|corner| {
                let corner = Vec3::new(sign(corner, 1), sign(corner, 2), sign(corner, 4));
                place.transform_vector3(corner * half).length()
            })
            .fold(0.0, f32::max);
        (place.transform_point3(centre), radius)
    }
}

impl Default for Aabb {
    fn default() -> Self {
        Self::unit_cube()
    }
}

/// Converts screen coordinates to a world-space ray using the camera matrices.
///
/// # Arguments
///
/// * `screen_x` - X coordinate in screen space (pixels from left)
/// * `screen_y` - Y coordinate in screen space (pixels from top)
/// * `viewport_width` - Width of the viewport in pixels
/// * `viewport_height` - Height of the viewport in pixels
/// * `view_proj` - Combined view-projection matrix
///
/// # Returns
///
/// A [`Ray`] in world space originating from the camera and passing through the screen point.
pub fn screen_to_ray(
    screen_x: f32,
    screen_y: f32,
    viewport_width: f32,
    viewport_height: f32,
    view_proj: Mat4,
) -> Ray {
    // Convert screen coordinates to Normalized Device Coordinates (NDC)
    // NDC range: x,y in [-1, 1], z in [0, 1] for wgpu (right-handed)
    let ndc_x = (2.0 * screen_x / viewport_width) - 1.0;
    let ndc_y = 1.0 - (2.0 * screen_y / viewport_height);

    // Invert the view-projection matrix to get world space
    let inv_view_proj = view_proj.inverse();

    // Create near and far points in NDC space
    // wgpu uses z in [0, 1] with 0 at near and 1 at far
    let near_ndc = Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
    let far_ndc = Vec4::new(ndc_x, ndc_y, 1.0, 1.0);

    // Transform to world space
    let near_world = inv_view_proj * near_ndc;
    let far_world = inv_view_proj * far_ndc;

    // Perspective divide
    let near_world = near_world.xyz() / near_world.w;
    let far_world = far_world.xyz() / far_world.w;

    // Ray from near to far
    Ray::new(near_world, far_world - near_world)
}

/// Tests if a ray intersects an axis-aligned bounding box using the slab method.
///
/// # Arguments
///
/// * `ray` - The ray to test
/// * `aabb` - The axis-aligned bounding box
///
/// # Returns
///
/// `Some(t)` where `t` is the distance along the ray to the nearest intersection point,
/// or `None` if there is no intersection. Negative `t` values indicate the box is behind
/// the ray origin.
pub fn ray_aabb_intersection(ray: &Ray, aabb: &Aabb) -> Option<f32> {
    // Slab method for ray-AABB intersection
    // For each axis, compute the t values where the ray intersects the two planes

    let mut t_min = f32::NEG_INFINITY;
    let mut t_max = f32::INFINITY;

    // X slab
    if ray.direction.x.abs() > f32::EPSILON {
        let t1 = (aabb.min.x - ray.origin.x) / ray.direction.x;
        let t2 = (aabb.max.x - ray.origin.x) / ray.direction.x;
        let t_near = t1.min(t2);
        let t_far = t1.max(t2);
        t_min = t_min.max(t_near);
        t_max = t_max.min(t_far);
    } else if ray.origin.x < aabb.min.x || ray.origin.x > aabb.max.x {
        return None;
    }

    // Y slab
    if ray.direction.y.abs() > f32::EPSILON {
        let t1 = (aabb.min.y - ray.origin.y) / ray.direction.y;
        let t2 = (aabb.max.y - ray.origin.y) / ray.direction.y;
        let t_near = t1.min(t2);
        let t_far = t1.max(t2);
        t_min = t_min.max(t_near);
        t_max = t_max.min(t_far);
    } else if ray.origin.y < aabb.min.y || ray.origin.y > aabb.max.y {
        return None;
    }

    // Z slab
    if ray.direction.z.abs() > f32::EPSILON {
        let t1 = (aabb.min.z - ray.origin.z) / ray.direction.z;
        let t2 = (aabb.max.z - ray.origin.z) / ray.direction.z;
        let t_near = t1.min(t2);
        let t_far = t1.max(t2);
        t_min = t_min.max(t_near);
        t_max = t_max.min(t_far);
    } else if ray.origin.z < aabb.min.z || ray.origin.z > aabb.max.z {
        return None;
    }

    // Check if there's a valid intersection
    if t_max >= t_min && t_max >= 0.0 {
        // Return the nearest positive intersection
        if t_min >= 0.0 {
            Some(t_min)
        } else {
            Some(t_max)
        }
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ray_new() {
        let ray = Ray::new(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(ray.origin, Vec3::ZERO);
        assert!((ray.direction.length() - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_ray_point_at() {
        let ray = Ray::new(Vec3::ZERO, Vec3::Z);
        assert_eq!(ray.point_at(5.0), Vec3::new(0.0, 0.0, 5.0));
    }

    #[test]
    fn test_ray_aabb_intersection_hit() {
        let ray = Ray::new(Vec3::new(0.0, 0.0, -5.0), Vec3::Z);
        let aabb = Aabb::unit_cube();

        let result = ray_aabb_intersection(&ray, &aabb);
        assert!(result.is_some());

        let t = result.unwrap();
        // Ray should hit the front face at z = -0.5, which is at t = 4.5
        assert!((t - 4.5).abs() < 0.001);
    }

    #[test]
    fn test_ray_aabb_intersection_miss() {
        let ray = Ray::new(Vec3::new(5.0, 0.0, -5.0), Vec3::Z);
        let aabb = Aabb::unit_cube();

        let result = ray_aabb_intersection(&ray, &aabb);
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_aabb_intersection_behind() {
        let ray = Ray::new(Vec3::new(0.0, 0.0, 5.0), Vec3::Z);
        let aabb = Aabb::unit_cube();

        // Box is behind the ray, but ray_aabb_intersection returns None for this case
        // since t_max < 0
        let result = ray_aabb_intersection(&ray, &aabb);
        assert!(result.is_none());
    }
}
