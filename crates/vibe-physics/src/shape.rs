//! The shape of the library for a `Collider`, with the scale of its entity.

use glam::Vec3;

use crate::rapier::prelude::*;

use crate::components::ColliderShape;
#[cfg(dim3)]
use crate::components::{ModelShapeState, TRIANGLE_COOKING};

/// In how many parts a round shape is cut when a scale that is not the same on every axis
/// turns it into a shape with flat faces.
const PARTS_OF_A_ROUND_SHAPE: u32 = 16;

/// The name of the variant, for the log.
#[cfg(dim3)]
pub(crate) fn name(shape: &ColliderShape) -> &'static str {
    match shape {
        ColliderShape::Box { .. } => "Box",
        ColliderShape::Sphere { .. } => "Sphere",
        ColliderShape::Capsule { .. } => "Capsule",
        ColliderShape::Cylinder { .. } => "Cylinder",
        ColliderShape::Cone { .. } => "Cone",
        ColliderShape::ConvexHull { .. } => "ConvexHull",
        ColliderShape::TriMesh { .. } => "TriMesh",
        ColliderShape::TriMeshAsGiven { .. } => "TriMeshAsGiven",
        ColliderShape::ModelTriMesh(_) => "ModelTriMesh",
        ColliderShape::ModelConvexHull(_) => "ModelConvexHull",
    }
}

/// The name of the variant, for the log.
#[cfg(dim2)]
pub(crate) fn name(shape: &ColliderShape) -> &'static str {
    match shape {
        ColliderShape::Box { .. } => "Box",
        ColliderShape::Circle { .. } => "Circle",
        ColliderShape::Capsule { .. } => "Capsule",
        ColliderShape::ConvexPolygon { .. } => "ConvexPolygon",
        ColliderShape::Segment { .. } => "Segment",
        ColliderShape::Segments { .. } => "Segments",
        ColliderShape::Triangle { .. } => "Triangle",
    }
}

/// Builds the shape with the scale of the entity. `None` when the library cannot build it
/// (REQ-PHYS-012).
pub(crate) fn build(shape: &ColliderShape, scale: Vec3) -> Option<SharedShape> {
    let scale = scale.abs();
    // Triangles that are cooked take the scale before the cooking: the cooking keeps a
    // direction for each edge, and a scale that is not the same on every axis would turn
    // those away from the faces, so that a body caught on the edges again (issue #1709).
    #[cfg(dim3)]
    if let ColliderShape::TriMesh { vertices, indices } = shape {
        if !scale.abs_diff_eq(Vec3::ONE, 1e-6) {
            let scaled: Vec<Vec3> = vertices.iter().map(|at| *at * scale).collect();
            return triangles(&scaled, indices, TRIANGLE_COOKING);
        }
    }
    let shape = unscaled(shape)?;
    if scale.abs_diff_eq(Vec3::ONE, 1e-6) {
        return Some(shape);
    }
    #[cfg(dim2)]
    let scale = scale.truncate();
    let scaled = shape.scale_dyn(scale, PARTS_OF_A_ROUND_SHAPE)?;
    Some(SharedShape(scaled.into()))
}

#[cfg(dim3)]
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
        // Cooked as the triangles of a model are, so that a body slides over the edges
        // between them (issue #1709).
        ColliderShape::TriMesh { vertices, indices } => {
            triangles(vertices, indices, TRIANGLE_COOKING)?
        }
        ColliderShape::TriMeshAsGiven { vertices, indices } => {
            triangles(vertices, indices, TriMeshFlags::empty())?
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

/// Triangles as a shape of the library, with the options given. `None` when an index names
/// no vertex, which the library does not check, when the library refuses them, and when the
/// cooking leaves no triangle: the library would keep a shape without bounds for those.
#[cfg(dim3)]
fn triangles(
    vertices: &[Vec3],
    indices: &[[u32; 3]],
    options: TriMeshFlags,
) -> Option<SharedShape> {
    let count = vertices.len();
    let in_range = |index: &u32| usize::try_from(*index).is_ok_and(|i| i < count);
    if !indices.iter().flatten().all(in_range) {
        return None;
    }
    let built = SharedShape::trimesh_with_flags(vertices.to_vec(), indices.to_vec(), options);
    let built = built.ok()?;
    let is_empty = built
        .as_trimesh()
        .is_none_or(|mesh| mesh.indices().is_empty());
    (!is_empty).then_some(built)
}

/// [`build`] for a use that does not read the cooking of triangles: a cast that a game asks
/// with the shape, and the lines that show it. Triangles made in code are then built as
/// they are given, which is several times quicker.
pub(crate) fn build_plain(shape: &ColliderShape, scale: Vec3) -> Option<SharedShape> {
    #[cfg(dim3)]
    if let ColliderShape::TriMesh { vertices, indices } = shape {
        let scale = scale.abs();
        let scaled: Vec<Vec3> = vertices.iter().map(|at| *at * scale).collect();
        return triangles(&scaled, indices, TriMeshFlags::empty());
    }
    build(shape, scale)
}

/// The triangles of an entity as they were cooked last, and what they were cooked from
/// (issue #1709). The cooking is dear, and an entity that is turned on again, or that gets
/// a body, has the same triangles as before.
#[cfg(dim3)]
pub(crate) struct Kept {
    vertices: Vec<Vec3>,
    indices: Vec<[u32; 3]>,
    scale: Vec3,
    shape: SharedShape,
}

/// [`build`] for the collider of an entity: cooked triangles are built once and kept in
/// `kept` for as long as the triangles and the scale of the entity stay the same.
#[cfg(dim3)]
pub(crate) fn build_for(
    kept: &mut Option<Kept>,
    shape: &ColliderShape,
    scale: Vec3,
) -> Option<SharedShape> {
    let ColliderShape::TriMesh { vertices, indices } = shape else {
        *kept = None;
        return build(shape, scale);
    };
    let same =
        |kept: &Kept| kept.scale == scale && kept.vertices == *vertices && kept.indices == *indices;
    if let Some(kept) = kept.as_ref().filter(|kept| same(kept)) {
        return Some(kept.shape.clone());
    }
    *kept = None;
    let built = build(shape, scale)?;
    *kept = Some(Kept {
        vertices: vertices.clone(),
        indices: indices.clone(),
        scale,
        shape: built.clone(),
    });
    Some(built)
}

#[cfg(dim2)]
fn unscaled(shape: &ColliderShape) -> Option<SharedShape> {
    let built = match shape {
        ColliderShape::Box { half_extents } => SharedShape::cuboid(half_extents.x, half_extents.y),
        ColliderShape::Circle { radius } => SharedShape::ball(*radius),
        ColliderShape::Capsule {
            half_height,
            radius,
        } => SharedShape::capsule_y(*half_height, *radius),
        // The library panics on fewer than two points, and a polygon needs three.
        ColliderShape::ConvexPolygon { points } if points.len() < 3 => return None,
        ColliderShape::ConvexPolygon { points } => SharedShape::convex_hull(points)?,
        ColliderShape::Segment { a, b } => SharedShape::segment(*a, *b),
        ColliderShape::Segments { segments } if segments.is_empty() => return None,
        ColliderShape::Segments { segments } => {
            let points = segments.iter().flatten().copied().collect();
            let count = u32::try_from(segments.len()).ok()?;
            let ends = (0..count).map(|index| [2 * index, 2 * index + 1]);
            SharedShape::polyline(points, Some(ends.collect()))
        }
        ColliderShape::Triangle { a, b, c } => SharedShape::triangle(*a, *b, *c),
    };
    Some(built)
}
