//! A cast that begins in a mesh of triangles (REQ-PHYS-018; REQ-PHYS-046, criterion 8).
//!
//! The library searches a mesh through its tree and keeps the first part that the shape
//! meets. A shape that lies in several triangles when its cast begins meets each of them at
//! the time 0, and which of them the tree gives first says nothing about the ground: beside
//! the triangle that the shape lies in, the nearest point of a triangle is on an edge, and
//! the normal from there rises over the face (the review of pull request 1730). So a hit
//! at the time 0 on a mesh of triangles is given again here, as that of the triangle that is
//! nearest to the middle of the shape ([`super::nearest`]), which is the rule of a grid of
//! heights ([`super::heights`]). A hit after the start is not touched.

use super::nearest::{to_keep, Met, Part};
use super::{Pose, QueryDispatcher, Shape, ShapeCastHit, ShapeCastOptions, Vector};
use crate::rapier::parry::bounding_volume::BoundingVolume;
use crate::rapier::parry::shape::CompositeShape;

/// What the cast of `shape` onto a collider of parts gives: `found`, the hit of the search
/// of the library, or in its place, when the collider is a mesh of triangles and the shape
/// lies in it at the start, the hit of the triangle that the shape lies in most.
pub(super) fn first_hit<D: ?Sized + QueryDispatcher>(
    dispatcher: &D,
    (collider, parts): (&dyn Shape, &dyn CompositeShape),
    moving: (&dyn Shape, &Pose),
    speed: Vector,
    options: ShapeCastOptions,
    found: Option<ShapeCastHit>,
) -> Option<ShapeCastHit> {
    let begins_in_it = found.is_some_and(|found| found.time_of_impact == 0.0);
    if !begins_in_it || collider.as_trimesh().is_none() {
        return found;
    }
    nearest_at_the_start(dispatcher, parts, moving, speed, options).or(found)
}

/// Of the parts that `shape` lies in when its cast begins, the hit of the one that is
/// nearest to the middle of the shape, and of several as near that of the part with the
/// lowest number, so that the answer does not follow the order of the tree. `None` when no
/// part is met at the time 0.
///
/// The parts are tried from the nearest on, and no further than one can still be as near as
/// one that was met: of a fine mesh that is one cast or two, and not one for each triangle
/// around the shape.
fn nearest_at_the_start<D: ?Sized + QueryDispatcher>(
    dispatcher: &D,
    parts: &dyn CompositeShape,
    (shape, pose): (&dyn Shape, &Pose),
    speed: Vector,
    options: ShapeCastOptions,
) -> Option<ShapeCastHit> {
    // A part is met at the time 0 when it is no further from the shape than the cast keeps.
    let kept = options.target_distance.max(0.0);
    let near = shape.compute_aabb(pose).loosened(kept);
    let mut around: Vec<(Part, u32)> = Vec::new();
    for number in parts.bvh().intersect_aabb(&near) {
        // The triangles of a mesh have no place of their own in it.
        parts.map_part_at(number, &mut |_, part, _| {
            around.extend(Part::new(part, pose.translation).map(|part| (part, number)));
        });
    }
    around.sort_unstable_by(|(one, _), (other, _)| one.apart.least.total_cmp(&other.apart.least));
    // The most that the nearest part that was met can be away.
    let mut nearest = f64::INFINITY;
    let mut met: Vec<Met> = Vec::new();
    for (near, number) in around {
        if near.apart.least > nearest {
            break;
        }
        parts.map_part_at(number, &mut |place, part, _| {
            let hit = on_part(dispatcher, (part, place), (shape, pose), speed, options);
            if let Some(hit) = hit.filter(|hit| hit.time_of_impact == 0.0) {
                nearest = nearest.min(near.apart.most);
                let subshape1 = number;
                let hit = ShapeCastHit { subshape1, ..hit };
                met.push(Met {
                    number,
                    part: near,
                    hit,
                });
            }
        });
    }
    to_keep(&met, pose.translation)
}

/// The cast against one part of a collider, which is at `place` in the frame of the
/// collider, as the search of the library makes it.
fn on_part<D: ?Sized + QueryDispatcher>(
    dispatcher: &D,
    (part, place): (&dyn Shape, Option<&Pose>),
    (shape, pose): (&dyn Shape, &Pose),
    speed: Vector,
    options: ShapeCastOptions,
) -> Option<ShapeCastHit> {
    let Some(place) = place else {
        return dispatcher
            .cast_shapes(pose, speed, part, shape, options)
            .ok()?;
    };
    let in_part = place.inv_mul(pose);
    let hit = dispatcher.cast_shapes(
        &in_part,
        place.rotation.inverse() * speed,
        part,
        shape,
        options,
    );
    hit.ok()?.map(|hit| hit.transform1_by(place))
}
