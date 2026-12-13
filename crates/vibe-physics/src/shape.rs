//! The shape of the library for a `Collider`, with the scale of its entity.

use glam::Vec3;

#[cfg(all(feature = "2d", not(feature = "3d")))]
use rapier2d::prelude::*;
#[cfg(feature = "3d")]
use rapier3d::prelude::*;

use crate::components::ColliderShape;
#[cfg(feature = "3d")]
use crate::components::ModelShapeState;

/// In how many parts a round shape is cut when a scale that is not the same on every axis
/// turns it into a shape with flat faces.
const PARTS_OF_A_ROUND_SHAPE: u32 = 16;

/// The name of the variant, for the log.
#[cfg(feature = "3d")]
pub(crate) fn name(shape: &ColliderShape) -> &'static str {
    match shape {
        ColliderShape::Box { .. } => "Box",
        ColliderShape::Sphere { .. } => "Sphere",
        ColliderShape::Capsule { .. } => "Capsule",
        ColliderShape::Cylinder { .. } => "Cylinder",
        ColliderShape::Cone { .. } => "Cone",
        ColliderShape::ConvexHull { .. } => "ConvexHull",
        ColliderShape::TriMesh { .. } => "TriMesh",
        ColliderShape::ModelTriMesh(_) => "ModelTriMesh",
        ColliderShape::ModelConvexHull(_) => "ModelConvexHull",
    }
}

/// The name of the variant, for the log.
#[cfg(all(feature = "2d", not(feature = "3d")))]
pub(crate) fn name(shape: &ColliderShape) -> &'static str {
    match shape {
        ColliderShape::Box { .. } => "Box",
        ColliderShape::Circle { .. } => "Circle",
        ColliderShape::Capsule { .. } => "Capsule",
        ColliderShape::ConvexPolygon { .. } => "ConvexPolygon",
        ColliderShape::Segment { .. } => "Segment",
        ColliderShape::Triangle { .. } => "Triangle",
    }
}

/// Builds the shape with the scale of the entity. `None` when the library cannot build it
/// (REQ-PHYS-012).
pub(crate) fn build(shape: &ColliderShape, scale: Vec3) -> Option<SharedShape> {
    let shape = unscaled(shape)?;
    let scale = scale.abs();
    if scale.abs_diff_eq(Vec3::ONE, 1e-6) {
        return Some(shape);
    }
    #[cfg(all(feature = "2d", not(feature = "3d")))]
    let scale = scale.truncate();
    let scaled = shape.scale_dyn(scale, PARTS_OF_A_ROUND_SHAPE)?;
    Some(SharedShape(scaled.into()))
}

#[cfg(feature = "3d")]
fn unscaled(shape: &ColliderShape) -> Option<SharedShape> {
    let built = match shape {
        ColliderShape::Box { half_extents } => {
            SharedShape::cuboid(half_extents.x, half_extents.y, half_extents.z)
        }
        ColliderShape::Sphere { radius } => SharedShape::ball(*radius),
        ColliderShape::Capsule {
            half_height,
            radius,
        } => SharedShape::capsule_y(*half_height, *radius),
        ColliderShape::Cylinder {
            half_height,
            radius,
        } => SharedShape::cylinder(*half_height, *radius),
        ColliderShape::Cone {
            half_height,
            radius,
        } => SharedShape::cone(*half_height, *radius),
        ColliderShape::ConvexHull { points } => SharedShape::convex_hull(points)?,
        ColliderShape::TriMesh { vertices, indices } => {
            // The library does not check that an index names a vertex.
            let count = vertices.len();
            let in_range = |index: &u32| usize::try_from(*index).is_ok_and(|i| i < count);
            if !indices.iter().flatten().all(in_range) {
                return None;
            }
            SharedShape::trimesh(vertices.clone(), indices.clone()).ok()?
        }
        // Cooked by the engine (REQ-PHYS-025). Scaling copies it, which is far quicker than
        // cooking.
        ColliderShape::ModelTriMesh(_) | ColliderShape::ModelConvexHull(_) => {
            match shape.model_state()? {
                ModelShapeState::Cooked(cooked) => cooked.shared().clone(),
                ModelShapeState::Waiting | ModelShapeState::Failed => return None,
            }
        }
    };
    Some(built)
}

#[cfg(all(feature = "2d", not(feature = "3d")))]
fn unscaled(shape: &ColliderShape) -> Option<SharedShape> {
    let built = match shape {
        ColliderShape::Box { half_extents } => SharedShape::cuboid(half_extents.x, half_extents.y),
        ColliderShape::Circle { radius } => SharedShape::ball(*radius),
        ColliderShape::Capsule {
            half_height,
            radius,
        } => SharedShape::capsule_y(*half_height, *radius),
        ColliderShape::ConvexPolygon { points } => SharedShape::convex_hull(points)?,
        ColliderShape::Segment { a, b } => SharedShape::segment(*a, *b),
        ColliderShape::Triangle { a, b, c } => SharedShape::triangle(*a, *b, *c),
    };
    Some(built)
}
