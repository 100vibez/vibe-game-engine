//! A cast onto a grid of heights (REQ-PHYS-046).
//!
//! The library walks the cells of the grid under the way of the shape and searches each
//! triangle in `f32`; on a slope that loses the ground, or finds it metres from where it is
//! (issue #1620). Here every triangle under the way of the shape is searched as the parts
//! of a mesh are, in `f64` ([`super::search`]), and the first hit is kept: the earliest,
//! and of the triangles that the shape lies in at its start the one that it lies in most
//! ([`to_keep`]).

use super::nearest::{from_the_middle, to_keep, Met};
use super::Vector;
use super::{cast as onto_convex, DefaultQueryDispatcher, Pose, QueryDispatcher};
use super::{Shape, ShapeCastHit, ShapeCastOptions, Unsupported};
use crate::rapier::parry::bounding_volume::BoundingVolume;
use crate::rapier::parry::shape::HeightField;

/// The cast of `shape`, at `pose` in the frame of the grid.
pub(super) fn cast(
    field: &HeightField,
    (shape, pose): (&dyn Shape, &Pose),
    speed: Vector,
    options: ShapeCastOptions,
) -> Option<ShapeCastHit> {
    let begin = shape.compute_aabb(pose);
    let grid = field.root_aabb();
    // No way is longer than to the far side of the grid.
    let far = (grid.center() - begin.center()).length()
        + grid.half_extents().length()
        + begin.half_extents().length();
    let longest = options
        .max_time_of_impact
        .min(far / speed.length().max(1e-12));
    // The shape stops as far before a triangle as the cast is to keep: what lies that far
    // beyond the way of the shape is met too.
    let kept = options.target_distance.max(0.0);
    let swept = begin
        .merged(&begin.translated(speed * longest))
        .loosened(kept);
    let mut at_the_start: Vec<Met> = Vec::new();
    let mut first: Option<ShapeCastHit> = None;
    let mut number = 0;
    field.map_elements_in_local_aabb(&swept, &mut |_, triangle| {
        number += 1;
        let hit = onto_convex(triangle, (shape, pose), speed, options);
        let hit = hit.unwrap_or_else(|Unsupported| {
            let library = DefaultQueryDispatcher.cast_shapes(pose, speed, triangle, shape, options);
            library.ok().flatten()
        });
        let Some(hit) = hit else { return };
        if hit.time_of_impact == 0.0 {
            let apart = from_the_middle(triangle, pose.translation);
            at_the_start.push(Met { apart, number, hit });
        } else if first.is_none_or(|first| hit.time_of_impact < first.time_of_impact) {
            first = Some(hit);
        }
    });
    to_keep(&at_the_start).map(|met| met.hit).or(first)
}
