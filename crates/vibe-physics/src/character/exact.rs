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
/// Where the two closest points have coordinates so large that `f32` has no two numbers
/// [`EXACT`] apart there, the search ends by their spacing: twice the spacing of `f32`, as a
/// part of the largest coordinate. That is 5 µm at 20 m and 48 µm at 200 m. The distance
/// is taken from points in the world, so without this the search never came to an end for
/// a ground that is high in the world or far from the centre of its collider (issue #1405).
const SPACING: f32 = 2.0 * f32::EPSILON;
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

    /// Where the shape gets onto a collider, over its parts. The parts are taken in the
    /// order in which the shape can reach them at the earliest, and no part is measured
    /// that it cannot reach before the ground that is found already: under a capsule on a
    /// mesh that leaves the few triangles under its axis.
    fn onto(
        &self,
        dispatcher: &dyn QueryDispatcher,
        handle: ColliderHandle,
        collider: &Collider,
    ) -> Option<Ground> {
        let pose = collider.position();
        let Some(parts) = collider.shape().as_composite_shape() else {
            let pair = Pair::new(self, pose, collider.shape());
            return pair.ground(dispatcher, handle, f32::MAX);
        };
        let mut near = Vec::new();
        for part in parts.bvh().intersect_aabb(&self.swept(pose)) {
            parts.map_part_at(part, &mut |local, shape, _| {
                let pose = local.map_or(*pose, |local| *pose * *local);
                near.push((Pair::new(self, &pose, shape).earliest(), part));
            });
        }
        near.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut lowest: Option<Ground> = None;
        for (earliest, part) in near {
            let before = lowest.as_ref().map_or(f32::MAX, |found| found.distance);
            if before <= earliest {
                break;
            }
            parts.map_part_at(part, &mut |local, shape, _| {
                let pose = local.map_or(*pose, |local| *pose * *local);
                let found = Pair::new(self, &pose, shape).ground(dispatcher, handle, before);
                lowest = first_of(lowest.take(), found);
            });
        }
        lowest
    }
}

/// The shape of a character and one convex part of the ground.
struct Pair<'a> {
    probe: &'a Probe<'a>,
    /// The pose of the part in the world.
    pose: Pose,
    /// What of the two shapes the library measures exactly ([`core()`]).
    mine: &'a dyn Shape,
    its: &'a dyn Shape,
    its_radius: f32,
    /// How far apart the two are when the surfaces of the shapes are a skin apart.
    keep: f32,
}

impl<'a> Pair<'a> {
    fn new(probe: &'a Probe<'a>, pose: &Pose, part: &'a dyn Shape) -> Self {
        let (mine, my_radius) = core(probe.shape);
        let (its, its_radius) = core(part);
        Self {
            probe,
            pose: *pose,
            mine,
            its,
            its_radius,
            keep: probe.skin + my_radius + its_radius,
        }
    }

    /// The least that the shape goes down before it can be at the part. Only the boxes
    /// around the two are looked at, which are no further apart than the two, and a move
    /// brings two shapes nearer by no more than its length.
    fn earliest(&self) -> f32 {
        let start = -self.probe.skin;
        let mine = self.mine.compute_aabb(&self.probe.moved(start));
        let its = self.its.compute_aabb(&self.pose);
        let gap = (its.mins - mine.maxs).max(mine.mins - its.maxs);
        start + gap.max(Vector::ZERO).length() - self.keep
    }

    /// Where the shape gets onto the part, by Newton's method on the distance of the two.
    /// The distance of two convex shapes is convex along a straight move, so a search that
    /// is over the place never passes it; one that starts in the skin goes up past it
    /// first. `None` when the part is beside the shape or further down than the reach,
    /// when the library gives no closest points (the two intersect, or it does not support
    /// the pair), and when the search does not end in its rounds.
    ///
    /// `None` too as soon as the shape cannot get onto the part before it went down by
    /// `before`, where another part holds it already: over the place, a move down by a
    /// length brings the two nearer by no more than that length.
    fn ground(
        &self,
        dispatcher: &dyn QueryDispatcher,
        collider: ColliderHandle,
        before: f32,
    ) -> Option<Ground> {
        let pose = &self.pose;
        // The cast starts higher by the skin too.
        let mut down = -self.probe.skin;
        for _ in 0..ROUNDS {
            let at = self.probe.moved(down);
            let between = at.inv_mul(pose);
            let closest = dispatcher.closest_points(&between, self.mine, self.its, Real::MAX);
            let Ok(ClosestPoints::WithinMargin(on_mine, on_its)) = closest else {
                return None;
            };
            let in_its = on_its;
            let on_its = pose.transform_point(on_its);
            let on_mine = at.transform_point(on_mine);
            let apart = on_mine - on_its;
            let distance = apart.length();
            let normal = apart / distance;
            if normal.y.partial_cmp(&LEAST_FALL) != Some(std::cmp::Ordering::Greater) {
                return None;
            }
            let left = distance - self.keep;
            if left >= 0.0 && down + left >= before {
                return None;
            }
            let step = left / normal.y;
            down += step;
            if down > self.probe.reach {
                return None;
            }
            let largest = on_mine.abs().max(on_its.abs()).max(in_its.abs());
            if step.abs() <= EXACT.max(SPACING * largest.max_element()) {
                let point = on_its + normal * self.its_radius;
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
