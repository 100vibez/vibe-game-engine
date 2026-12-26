//! A character climbs a step: up, forward, and down onto it (REQ-PHYS-021).
//!
//! The library has a step of its own, but it moves the character onto the step only when
//! the move of one call is as long as the room it asks for on the step. A step of the
//! simulation moves a walking character by a few centimetres, so it never climbs. This one
//! climbs by the move of one step, so the character goes over the edge in a few steps.

use crate::rapier::geometry::Shape;
use crate::rapier::math::Pose;
use crate::rapier::parry::query::ShapeCastOptions;
use crate::rapier::pipeline::QueryPipeline;

use super::ground::{ground_under, Ground};
use super::Vector;

/// The smallest move, in metres, that counts.
const SMALL: f32 = 1.0e-4;

/// The move of a character that walks by `walk` from `start` and goes up onto what is in
/// its way, with the ground it then stands on. The ground is not higher than `height` over
/// the ground under the character before. `None` when there is no such step, or no room
/// over the character or in front of it there.
pub(super) fn step_up(
    queries: &QueryPipeline,
    (shape, start): (&dyn Shape, &Pose),
    walk: Vector,
    height: f32,
    skin: f32,
) -> Option<(Vector, Ground)> {
    let (direction, length) = walk.try_normalize().map(|d| (d, walk.length()))?;
    let below = ground_under(queries, (shape, start), skin, height)?;
    let free = free_distance(queries, (shape, start), Vector::Y, height, skin);
    if free < SMALL {
        return None;
    }
    let raised = moved(start, Vector::Y * free);
    let forward = free_distance(queries, (shape, &raised), direction, length, skin);
    // The way of a slow character in one step is less than what counts as a move elsewhere.
    if forward < SMALL.min(0.5 * length) {
        return None;
    }
    let over = moved(&raised, direction * forward);
    let ground = ground_under(queries, (shape, &over), skin, free)?;
    if ground.point.y > below.point.y + height {
        return None;
    }
    let translation = direction * forward + Vector::Y * (free - ground.distance);
    Some((translation, ground))
}

/// How far a shape goes along `direction`, up to `length`, before it is closer than `skin`
/// to a collider.
fn free_distance(
    queries: &QueryPipeline,
    (shape, pose): (&dyn Shape, &Pose),
    direction: Vector,
    length: f32,
    skin: f32,
) -> f32 {
    let options = ShapeCastOptions {
        target_distance: skin,
        stop_at_penetration: false,
        max_time_of_impact: length,
        compute_impact_geometry_on_penetration: true,
    };
    queries
        .cast_shape(pose, direction, shape, options)
        .map_or(length, |(_, hit)| hit.time_of_impact.min(length))
}

fn moved(pose: &Pose, by: Vector) -> Pose {
    Pose::from_parts(pose.translation + by, pose.rotation)
}
