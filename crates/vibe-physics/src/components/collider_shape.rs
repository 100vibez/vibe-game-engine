//! The shapes of a 3D collider.

use glam::Vec3;
use serde::{Deserialize, Serialize};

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
    /// Triangles that a game makes in code, for bodies that do not move. They are cooked as
    /// those of a model are (REQ-PHYS-025): a body slides over the edges between them.
    ///
    /// The cooking is done in the frame in which the collider is made, and again whenever its
    /// triangles or its scale change. An entity that is turned off and on again, or that gets
    /// a body, keeps the triangles that it has, and a cast with this shape builds them as
    /// they are given. On a desktop processor of 2018 the frame that made them took 0.6 ms
    /// for 450 triangles, 56 ms for 20,000 and 2 s for 320,000. A game that makes such
    /// triangles again and again while it runs, and can do without the sliding, takes
    /// [`ColliderShape::TriMeshAsGiven`].
    TriMesh {
        vertices: Vec<Vec3>,
        indices: Vec<[u32; 3]>,
    },
    /// The triangles of a mesh of a model, for bodies that do not move (REQ-PHYS-025).
    ModelTriMesh(ModelShape),
    /// The convex hull of a mesh of a model, for bodies that move (REQ-PHYS-025).
    ModelConvexHull(ModelShape),
    // A scene in its binary form stores a shape by the place of its variant in this list
    // (REQ-SCENE-027), so a new variant goes at the end: put anywhere else it would turn
    // the shapes after it into other shapes in every scene stored before.
    /// Triangles that a game makes in code, built as they are given, without the cooking of
    /// [`ColliderShape::TriMesh`]. Making them is about four to eleven times quicker (0.2 ms
    /// for 450 triangles, 9 ms for 20,000, 0.18 s for 320,000, on the same processor), and
    /// the price is in the play: a body that slides over them can catch on the edges between
    /// two triangles, hop and lose its speed. For ground that is made anew while the game
    /// runs and that bodies fall on or rest on, not for ground that something slides or
    /// drives along.
    TriMeshAsGiven {
        vertices: Vec<Vec3>,
        indices: Vec<[u32; 3]>,
    },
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
