//! The shapes of a 3D collider.

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::heights_shape::HeightsShape;
use super::model_shape::ModelShape;

/// 3D collider shapes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ColliderShape {
    /// Box with half-extents.
    Box { half_extents: Vec3 },
    /// Sphere with radius.
    Sphere { radius: f32 },
    /// Capsule along Y axis.
    Capsule { half_height: f32, radius: f32 },
    /// Cylinder along Y axis.
    Cylinder { half_height: f32, radius: f32 },
    /// Cone along Y axis.
    Cone { half_height: f32, radius: f32 },
    /// Convex hull from points.
    ConvexHull { points: Vec<Vec3> },
    /// Triangle mesh (for static geometry only).
    TriMesh {
        vertices: Vec<Vec3>,
        indices: Vec<[u32; 3]>,
    },
    /// Ground from a grid of heights, for bodies that do not move (REQ-PHYS-046).
    Heights(HeightsShape),
    /// The triangles of a mesh of a model, for bodies that do not move (REQ-PHYS-025).
    ModelTriMesh(ModelShape),
    /// The convex hull of a mesh of a model, for bodies that move (REQ-PHYS-025).
    ModelConvexHull(ModelShape),
}

impl ColliderShape {
    /// Creates a box collider with the given half-extents.
    #[must_use]
    pub fn cuboid(half_x: f32, half_y: f32, half_z: f32) -> Self {
        Self::Box {
            half_extents: Vec3::new(half_x, half_y, half_z),
        }
    }

    /// Creates a sphere collider.
    #[must_use]
    pub fn sphere(radius: f32) -> Self {
        Self::Sphere { radius }
    }

    /// Creates a capsule collider.
    #[must_use]
    pub fn capsule(half_height: f32, radius: f32) -> Self {
        Self::Capsule {
            half_height,
            radius,
        }
    }

    /// Creates a cylinder collider.
    #[must_use]
    pub fn cylinder(half_height: f32, radius: f32) -> Self {
        Self::Cylinder {
            half_height,
            radius,
        }
    }
}
