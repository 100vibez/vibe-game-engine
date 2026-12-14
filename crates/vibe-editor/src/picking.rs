//! Entity picking and selection in the 3D viewport.
//!
//! The ray under the pointer comes from the engine ([`vibe_renderer::CameraView`]).
//! [`ray_aabb_intersection`] tests it against axis-aligned bounding boxes.

use glam::{Mat4, Vec3};
use vibe_renderer::Ray;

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
