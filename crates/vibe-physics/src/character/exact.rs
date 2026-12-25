//! How far a character can go down to the ground, measured by closest points
//! (REQ-PHYS-022, criterion 4; issue #1307).
//!
//! A cast of the library answers the same question, but its search ends by a tolerance
//! that grows with the size of the shapes. For a capsule over a box of a few metres its
//! answer is off by up to 0.8 mm, and for a box or a cylinder over a floor of 100 m by up to
//! 16 mm. A character that follows such an answer goes down and up again in every step.
//!
//! The closest points of two shapes with flat sides are exact to a part of a micrometre at
//! these sizes. A capsule is taken as its segment with a radius, because the search of the
//! library over a round shape is as rough as its cast. So the cast only finds a ground, and
//! how far it is comes from here. A shape made of parts, as a mesh of triangles, is
//! measured part by part: its closest point may be on a wall beside the character.

use crate::rapier::geometry::{Collider, ColliderHandle, Shape};
use crate::rapier::math::{Pose, Real};
use crate::rapier::parry::bounding_volume::{Aabb, BoundingVolume};
use crate::rapier::parry::query::{ClosestPoints, QueryDispatcher};
use crate::rapier::pipeline::QueryPipeline;

use super::ground::Ground;
use super::Vector;

/// The most rounds of the search for one part. On flat ground the first round is exact.
const ROUNDS: usize = 8;
/// The search ends when a round moves the shape by less than this, in metres.
const EXACT: f32 = 1.0e-6;
/// The least part of a move down that comes off the distance to a part, for the part to be
/// under the shape. A part that is steeper is beside it, as a wall.
const LEAST_FALL: f32 = 0.05;

/// The shape of a character at its pose, the skin that it keeps, and how far down the
/// ground is looked for.
pub(super) struct Probe<'a> {
    pub shape: &'a dyn Shape,
    pub pose: &'a Pose,
    pub skin: f32,
    pub reach: f32,
}

impl Probe<'_> {
    /// The ground that the shape reaches first on its way straight down, over the colliders
    /// that the queries see and that `admits` lets count.
    ///
    /// `cast` is the collider that the cast of the library found and how far down it put
    /// the shape. When this collider cannot be measured here, another counts only when the
    /// shape reaches it before that.
    pub(super) fn lowest(
        &self,
        queries: &QueryPipeline,
        cast: (ColliderHandle, f32),
        admits: impl Fn(&Ground) -> bool,
    ) -> Option<Ground> {
        let mut lowest = None;
        let mut limit = cast.1;
        for (handle, collider) in queries.intersect_aabb_conservative(self.swept(&Pose::IDENTITY)) {
            let found = self.onto(queries.dispatcher, handle, collider);
            let Some(found) = found.filter(&admits) else {
                continue;
            };
            if handle == cast.0 {
                limit = f32::MAX;
            }
            lowest = first_of(lowest, Some(found));
        }
        lowest.filter(|ground| ground.distance < limit)
    }

    /// The box around the shape on its whole way down, in the frame of `frame`, wider by
    /// the skin.
    fn swept(&self, frame: &Pose) -> Aabb {
        let at = |down: f32| {
            let moved = self.moved(down);
            self.shape.compute_aabb(&frame.inv_mul(&moved))
        };
        at(-self.skin).merged(&at(self.reach)).loosened(self.skin)
    }

    /// The pose of the shape after it went down by `down`.
    fn moved(&self, down: f32) -> Pose {
        let translation = self.pose.translation - Vector::Y * down;
        Pose::from_parts(translation, self.pose.rotation)
    }

    /// Where the shape gets onto a collider, over its parts.
    fn onto(
        &self,
        dispatcher: &dyn QueryDispatcher,
        handle: ColliderHandle,
        collider: &Collider,
    ) -> Option<Ground> {
        let pose = collider.position();
        let Some(parts) = collider.shape().as_composite_shape() else {
            return self.onto_part(dispatcher, handle, pose, collider.shape());
        };
        let near = self.swept(pose);
        let mut lowest = None;
        for part in parts.bvh().intersect_aabb(&near) {
            parts.map_part_at(part, &mut |local, shape, _| {
                let pose = local.map_or(*pose, |local| *pose * *local);
                let found = self.onto_part(dispatcher, handle, &pose, shape);
                lowest = first_of(lowest.take(), found);
            });
        }
        lowest
    }

    /// Where the shape gets onto one convex part, by Newton's method on the distance of
    /// the two. The distance of two convex shapes is convex along a straight move, so the
    /// search from above never passes the place. `None` when the part is beside the shape
    /// or further down than the reach, and when the library gives no closest points: the
    /// two intersect, or it does not support the pair.
    fn onto_part(
        &self,
        dispatcher: &dyn QueryDispatcher,
        collider: ColliderHandle,
        pose: &Pose,
        part: &dyn Shape,
    ) -> Option<Ground> {
        let (mine, my_radius) = core(self.shape);
        let (its, its_radius) = core(part);
        let keep = self.skin + my_radius + its_radius;
        // The cast starts higher by the skin too.
        let mut down = -self.skin;
        for _ in 0..ROUNDS {
            let at = self.moved(down);
            let closest = dispatcher.closest_points(&at.inv_mul(pose), mine, its, Real::MAX);
            let Ok(ClosestPoints::WithinMargin(on_mine, on_its)) = closest else {
                return None;
            };
            let on_its = pose.transform_point(on_its);
            let apart = at.transform_point(on_mine) - on_its;
            let distance = apart.length();
            let normal = apart / distance;
            if normal.y.partial_cmp(&LEAST_FALL) != Some(std::cmp::Ordering::Greater) {
                return None;
            }
            let step = (distance - keep) / normal.y;
            down += step;
            if down > self.reach {
                return None;
            }
            if step.abs() <= EXACT {
                let point = on_its + normal * its_radius;
                return Some(Ground {
                    collider,
                    distance: down,
                    normal,
                    point,
                });
            }
        }
        None
    }
}

/// The one of two grounds that the shape reaches first.
fn first_of(one: Option<Ground>, other: Option<Ground>) -> Option<Ground> {
    match (one, other) {
        (Some(one), Some(other)) if other.distance < one.distance => Some(other),
        (one, other) => one.or(other),
    }
}

/// The part of a shape that the library measures exactly, and how far the surface of the
/// shape is from it: the segment of a capsule and its radius, and any other shape as it is.
fn core(shape: &dyn Shape) -> (&dyn Shape, f32) {
    match shape.as_capsule() {
        Some(capsule) => (&capsule.segment, capsule.radius),
        None => (shape, 0.0),
    }
}
