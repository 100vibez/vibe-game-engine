//! The first collider on a ray.
//!
//! It is the walk of the library through the tree of the broad phase, with one change: a
//! grid of heights is asked by the engine's own ray ([`heights`], REQ-PHYS-046). Every
//! other shape is asked as the library asks it.

#[cfg(dim3)]
mod heights;

use crate::rapier::geometry::{ColliderHandle, Ray};
use crate::rapier::math::Real;
use crate::rapier::parry::query::RayIntersection;
use crate::rapier::pipeline::QueryPipeline;

/// The first collider that a ray meets within `longest` of its length and that the filter
/// of the queries admits, with the hit.
#[cfg(dim3)]
pub(crate) fn first(
    queries: &QueryPipeline<'_>,
    ray: &Ray,
    longest: Real,
    solid: bool,
) -> Option<(ColliderHandle, RayIntersection)> {
    use crate::rapier::parry::partitioning::BvhNode;

    let on_collider = |leaf: u32, nearest: Real| {
        let (collider, handle) = queries.colliders.get_unknown_gen(leaf)?;
        if !queries.filter.test(queries.bodies, handle, collider) {
            return None;
        }
        let (shape, pose) = (collider.shape(), collider.position());
        match shape.as_heightfield() {
            Some(field) => heights::cast(field, pose, ray, nearest),
            None => shape.cast_ray_and_get_normal(pose, ray, nearest, solid),
        }
    };
    let on_box = |node: &BvhNode, nearest: Real| node.cast_ray(ray, nearest);
    let (leaf, hit) = queries.bvh.find_best(longest, on_box, on_collider)?;
    let (_, handle) = queries.colliders.get_unknown_gen(leaf)?;
    Some((handle, hit))
}

/// The first collider that a ray meets within `longest` of its length and that the filter
/// of the queries admits, with the hit.
#[cfg(dim2)]
pub(crate) fn first(
    queries: &QueryPipeline<'_>,
    ray: &Ray,
    longest: Real,
    solid: bool,
) -> Option<(ColliderHandle, RayIntersection)> {
    queries.cast_ray_and_get_normal(ray, longest, solid)
}
