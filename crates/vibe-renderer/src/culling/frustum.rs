//! Frustum plane extraction for view frustum culling.
//!
//! This module provides utilities for extracting frustum planes from a
//! view-projection matrix, enabling efficient frustum culling on both
//! CPU and GPU.
//!
//! # Algorithm
//!
//! Uses the Gribb/Hartmann method to extract 6 frustum planes directly
//! from the combined view-projection matrix. Each plane is normalized
//! with its normal pointing inward (toward the frustum interior).
//!
//! # References
//!
//! - [Fast Extraction of Viewing Frustum Planes from the WorldView-Projection Matrix](http://www.cs.otago.ac.nz/postgrads/alexis/planeExtraction.pdf)
//! - Gil Gribb & Klaus Hartmann, "Fast Extraction of Viewing Frustum Planes"
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::culling::{Frustum, FrustumPlane};
//! use glam::Mat4;
//!
//! // Extract frustum from view-projection matrix
//! let view_proj = projection * view;
//! let frustum = Frustum::from_view_proj(&view_proj);
//!
//! // Test a point against the frustum
//! let point = glam::Vec3::new(0.0, 5.0, -10.0);
//! if frustum.contains_point(point) {
//!     println!("Point is inside frustum");
//! }
//!
//! // Test a bounding sphere
//! let center = glam::Vec3::new(0.0, 0.0, -5.0);
//! let radius = 2.0;
//! if frustum.intersects_sphere(center, radius) {
//!     println!("Sphere is at least partially visible");
//! }
//! ```

use glam::{Mat4, Vec3, Vec4};
use serde::{Deserialize, Serialize};

/// A plane in 3D space represented as ax + by + cz + d = 0.
///
/// The normal (a, b, c) points toward the positive half-space.
/// For frustum planes, this means the normal points inward toward
/// the frustum interior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FrustumPlane {
    /// Normal vector of the plane (a, b, c) - points inward for frustum planes.
    pub normal: Vec3,
    /// Distance from origin along the normal (d in ax + by + cz + d = 0).
    pub d: f32,
}

impl FrustumPlane {
    /// Creates a new frustum plane from a normal and distance.
    ///
    /// # Arguments
    ///
    /// * `normal` - The plane normal (does not need to be normalized)
    /// * `d` - The signed distance from the origin
    ///
    /// # Returns
    ///
    /// A normalized plane with unit normal.
    #[inline]
    #[must_use]
    pub fn new(normal: Vec3, d: f32) -> Self {
        let len = normal.length();
        if len > f32::EPSILON {
            Self {
                normal: normal / len,
                d: d / len,
            }
        } else {
            Self::default()
        }
    }

    /// Creates a plane from a Vec4 where xyz is the normal and w is d.
    ///
    /// The plane is automatically normalized.
    #[inline]
    #[must_use]
    pub fn from_vec4(v: Vec4) -> Self {
        Self::new(v.truncate(), v.w)
    }

    /// Returns the plane as a Vec4 (normal.x, normal.y, normal.z, d).
    ///
    /// This format is suitable for GPU uniform buffers.
    #[inline]
    #[must_use]
    pub fn as_vec4(&self) -> Vec4 {
        Vec4::new(self.normal.x, self.normal.y, self.normal.z, self.d)
    }

    /// Computes the signed distance from a point to this plane.
    ///
    /// # Arguments
    ///
    /// * `point` - The point to test
    ///
    /// # Returns
    ///
    /// * Positive if the point is on the normal side (inside for frustum planes)
    /// * Negative if the point is on the opposite side (outside for frustum planes)
    /// * Zero if the point is on the plane
    #[inline]
    #[must_use]
    pub fn signed_distance(&self, point: Vec3) -> f32 {
        self.normal.dot(point) + self.d
    }

    /// Tests if a point is on the positive side of the plane.
    ///
    /// For frustum planes (with inward-pointing normals), this returns
    /// true if the point is inside the half-space bounded by this plane.
    #[inline]
    #[must_use]
    pub fn is_point_inside(&self, point: Vec3) -> bool {
        self.signed_distance(point) >= 0.0
    }

    /// Tests if a sphere is at least partially on the positive side.
    ///
    /// # Arguments
    ///
    /// * `center` - Sphere center
    /// * `radius` - Sphere radius
    ///
    /// # Returns
    ///
    /// * `true` if the sphere intersects or is inside the positive half-space
    /// * `false` if the sphere is completely in the negative half-space
    #[inline]
    #[must_use]
    pub fn intersects_sphere(&self, center: Vec3, radius: f32) -> bool {
        self.signed_distance(center) >= -radius
    }
}

/// Frustum plane indices for clarity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum FrustumPlaneIndex {
    /// Left plane (x = -1 in NDC)
    Left = 0,
    /// Right plane (x = +1 in NDC)
    Right = 1,
    /// Bottom plane (y = -1 in NDC)
    Bottom = 2,
    /// Top plane (y = +1 in NDC)
    Top = 3,
    /// Near plane (z = 0 in NDC for wgpu/Vulkan)
    Near = 4,
    /// Far plane (z = 1 in NDC)
    Far = 5,
}

/// A view frustum defined by 6 planes.
///
/// All planes have normals pointing inward, toward the frustum interior.
/// This allows simple visibility tests: a point is inside the frustum if
/// it has a non-negative signed distance to all 6 planes.
///
/// # Plane Order
///
/// 0. Left
/// 1. Right
/// 2. Bottom
/// 3. Top
/// 4. Near
/// 5. Far
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Frustum {
    /// The 6 frustum planes in order: left, right, bottom, top, near, far.
    pub planes: [FrustumPlane; 6],
}

impl Frustum {
    /// Extracts frustum planes from a view-projection matrix using the
    /// Gribb/Hartmann method.
    ///
    /// This method works with any projection type (perspective, orthographic)
    /// and directly extracts normalized planes from the combined matrix.
    ///
    /// # Arguments
    ///
    /// * `view_proj` - The combined view-projection matrix (P * V)
    ///
    /// # Returns
    ///
    /// A `Frustum` with 6 planes, all normalized with inward-pointing normals.
    ///
    /// # Algorithm
    ///
    /// For a clip-space point c = M * p where M is the view-projection matrix:
    /// - Left plane:   c.w + c.x >= 0  =>  row4 + row1
    /// - Right plane:  c.w - c.x >= 0  =>  row4 - row1
    /// - Bottom plane: c.w + c.y >= 0  =>  row4 + row2
    /// - Top plane:    c.w - c.y >= 0  =>  row4 - row2
    /// - Near plane:   c.z >= 0        =>  row3 (for wgpu 0-to-1 depth)
    /// - Far plane:    c.w - c.z >= 0  =>  row4 - row3
    #[must_use]
    pub fn from_view_proj(view_proj: &Mat4) -> Self {
        // Extract rows from the matrix (column-major, so we transpose conceptually)
        let row1 = Vec4::new(
            view_proj.x_axis.x,
            view_proj.y_axis.x,
            view_proj.z_axis.x,
            view_proj.w_axis.x,
        );
        let row2 = Vec4::new(
            view_proj.x_axis.y,
            view_proj.y_axis.y,
            view_proj.z_axis.y,
            view_proj.w_axis.y,
        );
        let row3 = Vec4::new(
            view_proj.x_axis.z,
            view_proj.y_axis.z,
            view_proj.z_axis.z,
            view_proj.w_axis.z,
        );
        let row4 = Vec4::new(
            view_proj.x_axis.w,
            view_proj.y_axis.w,
            view_proj.z_axis.w,
            view_proj.w_axis.w,
        );

        // Extract planes using Gribb/Hartmann method
        // Planes are extracted so normals point INTO the frustum

        // Left plane: row4 + row1
        let left = row4 + row1;

        // Right plane: row4 - row1
        let right = row4 - row1;

        // Bottom plane: row4 + row2
        let bottom = row4 + row2;

        // Top plane: row4 - row2
        let top = row4 - row2;

        // Near plane: row3 (for wgpu/Vulkan 0-to-1 depth range)
        // This differs from OpenGL which uses row4 + row3
        let near = row3;

        // Far plane: row4 - row3
        let far = row4 - row3;

        Self {
            planes: [
                FrustumPlane::from_vec4(left),
                FrustumPlane::from_vec4(right),
                FrustumPlane::from_vec4(bottom),
                FrustumPlane::from_vec4(top),
                FrustumPlane::from_vec4(near),
                FrustumPlane::from_vec4(far),
            ],
        }
    }

    /// Returns the planes as an array of Vec4 for GPU upload.
    ///
    /// Each Vec4 contains (normal.x, normal.y, normal.z, d).
    #[inline]
    #[must_use]
    pub fn as_vec4_array(&self) -> [Vec4; 6] {
        [
            self.planes[0].as_vec4(),
            self.planes[1].as_vec4(),
            self.planes[2].as_vec4(),
            self.planes[3].as_vec4(),
            self.planes[4].as_vec4(),
            self.planes[5].as_vec4(),
        ]
    }

    /// Gets a plane by index.
    #[inline]
    #[must_use]
    pub fn plane(&self, index: FrustumPlaneIndex) -> &FrustumPlane {
        &self.planes[index as usize]
    }

    /// Tests if a point is inside the frustum.
    ///
    /// A point is inside if it has non-negative signed distance to all 6 planes.
    ///
    /// # Arguments
    ///
    /// * `point` - The point to test
    ///
    /// # Returns
    ///
    /// `true` if the point is inside or on the frustum boundary.
    #[inline]
    #[must_use]
    pub fn contains_point(&self, point: Vec3) -> bool {
        for plane in &self.planes {
            if !plane.is_point_inside(point) {
                return false;
            }
        }
        true
    }

    /// Tests if a bounding sphere intersects the frustum.
    ///
    /// Uses conservative sphere-plane tests. A sphere is considered
    /// visible if it's at least partially inside all 6 planes.
    ///
    /// # Arguments
    ///
    /// * `center` - World space center of the sphere
    /// * `radius` - Radius of the sphere
    ///
    /// # Returns
    ///
    /// * `true` if the sphere is at least partially inside the frustum
    /// * `false` if the sphere is completely outside any plane
    #[inline]
    #[must_use]
    pub fn intersects_sphere(&self, center: Vec3, radius: f32) -> bool {
        for plane in &self.planes {
            if !plane.intersects_sphere(center, radius) {
                return false;
            }
        }
        true
    }

    /// Tests if an axis-aligned bounding box (AABB) intersects the frustum.
    ///
    /// Uses the "positive vertex" test for each plane.
    ///
    /// # Arguments
    ///
    /// * `min` - Minimum corner of the AABB
    /// * `max` - Maximum corner of the AABB
    ///
    /// # Returns
    ///
    /// * `true` if the AABB is at least partially inside the frustum
    /// * `false` if the AABB is completely outside any plane
    #[must_use]
    pub fn intersects_aabb(&self, min: Vec3, max: Vec3) -> bool {
        for plane in &self.planes {
            // Find the "positive vertex" - the corner most in the direction of the plane normal
            let p_vertex = Vec3::new(
                if plane.normal.x >= 0.0 { max.x } else { min.x },
                if plane.normal.y >= 0.0 { max.y } else { min.y },
                if plane.normal.z >= 0.0 { max.z } else { min.z },
            );

            // If the positive vertex is outside this plane, the entire AABB is outside
            if !plane.is_point_inside(p_vertex) {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::proj::directx;
    use glam::camera::rh::view::look_at_mat4;
    use glam::Mat4;
    use std::f32::consts::PI;

    fn create_test_view_proj() -> Mat4 {
        let projection = directx::perspective(PI / 4.0, 16.0 / 9.0, 0.1, 100.0);
        let view = look_at_mat4(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Vec3::Y);
        projection * view
    }

    #[test]
    fn test_frustum_plane_signed_distance() {
        // XY plane at origin with normal pointing +Z
        let plane = FrustumPlane::new(Vec3::Z, 0.0);

        // Point in front of plane (positive Z)
        assert!(plane.signed_distance(Vec3::new(0.0, 0.0, 1.0)) > 0.0);

        // Point behind plane (negative Z)
        assert!(plane.signed_distance(Vec3::new(0.0, 0.0, -1.0)) < 0.0);

        // Point on plane
        assert!((plane.signed_distance(Vec3::ZERO)).abs() < 0.001);
    }

    #[test]
    fn test_frustum_plane_sphere_intersection() {
        let plane = FrustumPlane::new(Vec3::Z, 0.0);

        // Sphere in front of plane
        assert!(plane.intersects_sphere(Vec3::new(0.0, 0.0, 2.0), 1.0));

        // Sphere intersecting plane
        assert!(plane.intersects_sphere(Vec3::new(0.0, 0.0, 0.5), 1.0));

        // Sphere behind plane but touching
        assert!(plane.intersects_sphere(Vec3::new(0.0, 0.0, -0.5), 1.0));

        // Sphere completely behind plane
        assert!(!plane.intersects_sphere(Vec3::new(0.0, 0.0, -2.0), 0.5));
    }

    #[test]
    fn test_frustum_from_view_proj() {
        let view_proj = create_test_view_proj();
        let frustum = Frustum::from_view_proj(&view_proj);

        // All planes should be normalized
        for plane in &frustum.planes {
            let normal_len = plane.normal.length();
            assert!(
                (normal_len - 1.0).abs() < 0.001,
                "Plane normal should be normalized, got length {normal_len}"
            );
        }
    }

    #[test]
    fn test_frustum_contains_origin() {
        let view_proj = create_test_view_proj();
        let frustum = Frustum::from_view_proj(&view_proj);

        // Origin should be inside the frustum (camera at z=5 looking at origin)
        assert!(frustum.contains_point(Vec3::ZERO));
    }

    #[test]
    fn test_frustum_point_outside() {
        let view_proj = create_test_view_proj();
        let frustum = Frustum::from_view_proj(&view_proj);

        // Point far to the side should be outside
        assert!(!frustum.contains_point(Vec3::new(100.0, 0.0, 0.0)));

        // Point behind camera should be outside
        assert!(!frustum.contains_point(Vec3::new(0.0, 0.0, 10.0)));

        // Point beyond far plane should be outside
        assert!(!frustum.contains_point(Vec3::new(0.0, 0.0, -200.0)));
    }

    #[test]
    fn test_frustum_sphere_inside() {
        let view_proj = create_test_view_proj();
        let frustum = Frustum::from_view_proj(&view_proj);

        // Sphere at origin should be visible
        assert!(frustum.intersects_sphere(Vec3::ZERO, 1.0));
    }

    #[test]
    fn test_frustum_sphere_outside() {
        let view_proj = create_test_view_proj();
        let frustum = Frustum::from_view_proj(&view_proj);

        // Sphere far to the side should be outside
        assert!(!frustum.intersects_sphere(Vec3::new(100.0, 0.0, 0.0), 1.0));
    }

    #[test]
    fn test_frustum_aabb_inside() {
        let view_proj = create_test_view_proj();
        let frustum = Frustum::from_view_proj(&view_proj);

        // Small box at origin should be visible
        let min = Vec3::new(-1.0, -1.0, -1.0);
        let max = Vec3::new(1.0, 1.0, 1.0);
        assert!(frustum.intersects_aabb(min, max));
    }

    #[test]
    fn test_frustum_aabb_outside() {
        let view_proj = create_test_view_proj();
        let frustum = Frustum::from_view_proj(&view_proj);

        // Box far to the side should be outside
        let min = Vec3::new(50.0, 0.0, 0.0);
        let max = Vec3::new(52.0, 2.0, 2.0);
        assert!(!frustum.intersects_aabb(min, max));
    }

    #[test]
    fn test_frustum_as_vec4_array() {
        let view_proj = create_test_view_proj();
        let frustum = Frustum::from_view_proj(&view_proj);
        let planes_vec4 = frustum.as_vec4_array();

        // Should have 6 planes
        assert_eq!(planes_vec4.len(), 6);

        // Each should match the corresponding plane
        for (i, &vec4) in planes_vec4.iter().enumerate() {
            let plane = &frustum.planes[i];
            assert_eq!(vec4.x, plane.normal.x);
            assert_eq!(vec4.y, plane.normal.y);
            assert_eq!(vec4.z, plane.normal.z);
            assert_eq!(vec4.w, plane.d);
        }
    }
}
