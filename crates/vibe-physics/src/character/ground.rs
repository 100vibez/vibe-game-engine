//! The ground under a character (REQ-PHYS-021, REQ-PHYS-022).

use crate::rapier::geometry::{ColliderHandle, Shape, SharedShape};
use crate::rapier::math::Pose;
use crate::rapier::parry::query::{Ray, ShapeCastOptions};
use crate::rapier::pipeline::QueryPipeline;

use super::exact::{Probe, LEAST_FALL};
use super::{across, Vector};

/// How far to the side of the point of contact, in metres, the normal of the ground is
/// read: onto the surface that holds the character, and not on its edge.
const PROBE_SIDE: f32 = 0.01;
/// How high over the point of contact, in metres, the ray that reads the normal starts.
const PROBE_HEIGHT: f32 = 0.05;

/// Ground found under a character.
pub(super) struct Ground {
    /// The collider of the ground.
    pub collider: ColliderHandle,
    /// How far the character can go down before it keeps only its skin to the ground.
    pub distance: f32,
    /// The normal of the surface that holds the character, out of it.
    pub normal: Vector,
    /// Where the character touches the ground, in the world.
    pub point: Vector,
}

/// The ground under a shape at `pose`, within `reach` straight down, when the shape keeps
/// `skin` to it.
///
/// The cast starts higher by the skin. Colliders that are closer than the skin where a cast
/// starts can be missed by it, and the ground under a character is that close.
///
/// What counts is the measure by the closest points of the two shapes (`exact`). The answer of
/// the cast is too rough for a character to stand by: it is off by millimetres, misses a large
/// ground at some places, and finds the side of a deck that the shape only grazes. It stays for
/// a collider that cannot be measured, unless its contact is as steep as a wall.
pub(super) fn ground_under(
    queries: &QueryPipeline,
    (shape, pose): (&dyn Shape, &Pose),
    skin: f32,
    reach: f32,
) -> Option<Ground> {
    let lifted = Pose::from_parts(pose.translation + Vector::Y * skin, pose.rotation);
    let cast = |shape: &dyn Shape| {
        let options = ShapeCastOptions {
            target_distance: skin,
            stop_at_penetration: false,
            max_time_of_impact: reach + skin,
            compute_impact_geometry_on_penetration: true,
        };
        let (collider, hit) = queries.cast_shape(&lifted, Vector::NEG_Y, shape, options)?;
        Some(Ground {
            collider,
            distance: hit.time_of_impact - skin,
            normal: hit.normal1,
            point: hit.witness1,
        })
    };
    // The edge of something that the character stands next to, as a step higher than it
    // climbs, is not under it. A thinner shape passes it and finds what is. Only the cast needs
    // that: the measure tells itself what is beside the shape, and a thinner shape would rest
    // lower on a slope.
    let sweep = match cast(shape) {
        Some(found) if beside(shape, pose, found.point, skin) => {
            thinner(shape, skin).and_then(|thin| cast(thin.as_ref()))
        }
        found => found,
    };
    let probe = Probe {
        shape,
        pose,
        skin,
        reach,
    };
    let sweep = sweep.filter(|found| found.normal.y > LEAST_FALL);
    let mut ground = probe.lowest(queries, sweep)?;
    let normal = surface_normal(queries, ground.collider, ground.point, pose.translation);
    ground.normal = normal.unwrap_or(ground.normal);
    Some(ground)
}

/// Whether a contact is beside the shape rather than under it: not lower
/// than the centre of its round bottom. The shape counts as it is turned: a capsule that lies on
/// its side has its round bottom along all of its length.
pub(super) fn beside(shape: &dyn Shape, pose: &Pose, contact: Vector, skin: f32) -> bool {
    let half = turned_box(shape, pose);
    let centre = pose.translation.y - (half.y - width_of(half)).max(0.0);
    contact.y > centre - 0.5 * skin
}

/// Whether a contact is nearer to the axis of the shape than its side, seen from above.
pub(super) fn is_in(shape: &dyn Shape, pose: &Pose, contact: Vector) -> bool {
    let out = across(contact - pose.translation).length();
    out < width_of(turned_box(shape, pose))
}

/// Half the box around the shape as it is turned.
pub(super) fn turned_box(shape: &dyn Shape, pose: &Pose) -> Vector {
    let turned = Pose::from_parts(Vector::ZERO, pose.rotation);
    shape.compute_aabb(&turned).half_extents()
}

/// A capsule as high as the shape and thinner by two skins, with the same bottom.
fn thinner(shape: &dyn Shape, skin: f32) -> Option<SharedShape> {
    let half = shape.compute_local_aabb().half_extents();
    let radius = width_of(half) - 2.0 * skin;
    if radius <= 0.0 {
        return None;
    }
    Some(SharedShape::capsule_y((half.y - radius).max(0.0), radius))
}

/// The normal of the surface at a contact, read by a short ray straight down next to it.
///
/// The normal of a contact with the edge of a step points from the edge to the round
/// bottom of the character, so it is steep while the step is flat. The ray finds the top of
/// the step. It starts a little away from the axis of the character, on the side of the
/// contact: on the step, when the character is still over the floor before it.
fn surface_normal(
    queries: &QueryPipeline,
    collider: ColliderHandle,
    contact: Vector,
    axis: Vector,
) -> Option<Vector> {
    let side = across(contact - axis).normalize_or_zero();
    let origin = contact + side * PROBE_SIDE + Vector::Y * PROBE_HEIGHT;
    let ray = Ray::new(origin, Vector::NEG_Y);
    let (found, hit) = crate::query::ray::first(queries, &ray, 2.0 * PROBE_HEIGHT, true)?;
    let usable = found == collider && hit.time_of_impact > 0.0;
    usable.then_some(hit.normal)
}

/// Half the width of a box of these half extents: the largest across up.
pub(super) fn width_of(half: Vector) -> f32 {
    across(half).max_element()
}
