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
//! library over a round shape is as rough as its cast, and a ball as its centre with a
//! radius. So the cast only finds a ground, and how far it is comes from here. A shape made
//! of parts, as a mesh of triangles, is measured part by part: its closest point may be on
//! a wall beside the character. Of the parts, only those are measured that the shape can
//! reach first (issue #1405).

#[cfg(dim3)]
mod faces;

use std::cell::RefCell;

use crate::rapier::geometry::{Ball, Collider, ColliderHandle, Shape};
use crate::rapier::math::{Pose, Real};
use crate::rapier::parry::bounding_volume::{Aabb, BoundingVolume};
use crate::rapier::parry::query::{ClosestPoints, QueryDispatcher};
use crate::rapier::parry::shape::CompositeShape;
use crate::rapier::pipeline::QueryPipeline;

use super::ground::Ground;
use super::Vector;
#[cfg(dim3)]
use faces::{Faces, Plane};

/// The most rounds of the search for one part. On flat ground the first round is exact.
const ROUNDS: usize = 8;
/// The search ends when less than this is left of the distance to the place, in metres.
const EXACT: f32 = 1.0e-6;
/// Where the two closest points have coordinates so large that `f32` has no two numbers
/// [`EXACT`] apart there, the search ends by their spacing: twice the spacing of `f32`, as a
/// part of the largest coordinate. That is 5 µm at 20 m and 48 µm at 200 m. The distance
/// is taken from points in the world, so without this the search never came to an end for
/// a ground that is high in the world or far from the centre of its collider (issue #1405).
const SPACING: f32 = 2.0 * f32::EPSILON;
/// A shape counts as possibly in the skin of a part until the boxes around the two are
/// further apart than the skin asks by this many times the rounding of the numbers
/// ([`rounding`]): the boxes are rounded too.
const SURE: f32 = 4.0;
/// The least part of a move down that comes off the distance to a part, for the part to be
/// under the shape. A part that is steeper is beside it, as a wall.
pub(super) const LEAST_FALL: f32 = 0.05;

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
            let pair = Pair::new(self, pose, collider.shape());
            return pair.ground(dispatcher, handle);
        };
        NEAR.with_borrow_mut(|near| self.onto_parts((parts, pose), dispatcher, handle, near))
    }

    /// Where the shape gets onto a collider of parts. The parts are taken in the order in
    /// which the shape can reach them at the earliest ([`Pair::earliest`]), and no part is
    /// measured that it cannot reach before the ground that is found already: under a
    /// capsule on a level mesh that leaves the few triangles under its axis, and under a
    /// flat bottom on level triangles the first of them. `near` is room for the list.
    fn onto_parts(
        &self,
        (parts, pose): (&dyn CompositeShape, &Pose),
        dispatcher: &dyn QueryDispatcher,
        handle: ColliderHandle,
        near: &mut Vec<(f32, u32)>,
    ) -> Option<Ground> {
        let mine = core(self.shape).0.compute_aabb(&self.moved(-self.skin));
        near.clear();
        for part in parts.bvh().intersect_aabb(&self.swept(pose)) {
            parts.map_part_at(part, &mut |local, shape, _| {
                let pose = local.map_or(*pose, |local| *pose * *local);
                near.push((Pair::new(self, &pose, shape).earliest(&mine), part));
            });
        }
        near.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut lowest: Option<Ground> = None;
        for &(earliest, part) in near.iter() {
            let before = lowest.as_ref().map_or(f32::MAX, |found| found.distance);
            if before <= earliest {
                break;
            }
            parts.map_part_at(part, &mut |local, shape, _| {
                let pose = local.map_or(*pose, |local| *pose * *local);
                let found = Pair::new(self, &pose, shape).ground(dispatcher, handle);
                lowest = first_of(lowest.take(), found);
            });
        }
        lowest
    }
}

thread_local! {
    /// The parts near a shape with their earliest reach, kept from call to call so that a
    /// call needs no memory of its own.
    static NEAR: RefCell<Vec<(f32, u32)>> = const { RefCell::new(Vec::new()) };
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

    /// The least that the shape goes down before it can be at the part, and the rounding
    /// of the measure more: a part that could win by less than the measure can tell, as
    /// one of many level triangles under a flat bottom, does not need to be measured. Only
    /// the boxes around the two are looked at, which are no further apart than the two,
    /// and a move brings two shapes nearer by no more than its length.
    ///
    /// That rule holds for a shape that is not in the skin of the part yet. Where the boxes
    /// are too near to say so, the shape may be in the skin already, and its place is then
    /// somewhere up: nothing is known, and the part is measured before all others.
    ///
    /// `mine` is the box around the shape where the search starts, a skin higher.
    fn earliest(&self, mine: &Aabb) -> f32 {
        let start = -self.probe.skin;
        let its = self.its.compute_aabb(&self.pose);
        let gap = (its.mins - mine.maxs).max(mine.mins - its.maxs);
        let gap = gap.max(Vector::ZERO).length();
        // The sides of the boxes that make the gap are no further out than this.
        let largest = mine.mins.abs().max(mine.maxs.abs()).max_element() + gap;
        let rounding = rounding(Vector::splat(largest));
        if gap <= self.keep + SURE * rounding {
            return f32::NEG_INFINITY;
        }
        start + gap - self.keep + rounding
    }

    /// Where the shape gets onto the part. A triangle and a box are measured by the planes of
    /// their sides where that is the answer, and by the pieces of them near the shape when
    /// they have far corners.
    #[cfg(dim3)]
    fn ground(&self, dispatcher: &dyn QueryDispatcher, collider: ColliderHandle) -> Option<Ground> {
        let faces = Faces::of(self.its, &self.pose, self.probe);
        let place = self.probe.pose.translation;
        match faces.plane(self.probe, self.mine, self.keep) {
            Plane::Ground(distance, normal, point) => {
                return Some(Ground {
                    collider,
                    distance,
                    normal,
                    point: place + point,
                })
            }
            Plane::TooFar => return None,
            Plane::Beside => {}
        }
        let Some(pieces) = faces.near(self.probe, self.mine, self.keep) else {
            return self.search(dispatcher, collider);
        };
        let pose = Pose::from_translation(place);
        let grounds = pieces.iter().map(|piece| {
            let pair = Pair::new(self.probe, &pose, piece);
            pair.search(dispatcher, collider)
        });
        grounds.fold(None, first_of)
    }

    /// Where the shape gets onto the part.
    #[cfg(dim2)]
    fn ground(&self, dispatcher: &dyn QueryDispatcher, collider: ColliderHandle) -> Option<Ground> {
        self.search(dispatcher, collider)
    }

    /// Where the shape gets onto the part, by Newton's method on the distance of the two.
    /// The distance of two convex shapes is convex along a straight move, so a search that
    /// is over the place never passes it; one that starts in the skin goes up past it
    /// first. `None` when the part is beside the shape or further down than the reach,
    /// when the library gives no closest points (the two intersect, or it does not support
    /// the pair), and when the search does not end in its rounds.
    fn search(&self, dispatcher: &dyn QueryDispatcher, collider: ColliderHandle) -> Option<Ground> {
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
            let exact = rounding(on_mine.abs().max(on_its.abs()).max(in_its.abs()));
            let left = distance - self.keep;
            let step = left / normal.y;
            down += step;
            if down > self.probe.reach {
                return None;
            }
            // What is rounded is the distance. A step on a steep part is many times the rest
            // of the distance, and would never be as small as the rounding.
            if left.abs() <= exact {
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

/// How near two numbers of a measure are when they differ by rounding alone, in metres:
/// [`EXACT`], or the spacing of `f32` at coordinates as large as the largest of `places`
/// ([`SPACING`]).
fn rounding(places: Vector) -> f32 {
    EXACT.max(SPACING * places.max_element())
}

/// The one of two grounds that the shape reaches first.
fn first_of(one: Option<Ground>, other: Option<Ground>) -> Option<Ground> {
    match (one, other) {
        (Some(one), Some(other)) if other.distance < one.distance => Some(other),
        (one, other) => one.or(other),
    }
}

/// The part of a shape that the library measures exactly, and how far the surface of the
/// shape is from it: the segment of a capsule and its radius, the centre of a ball and its
/// radius, and any other shape as it is. The box around a segment or a centre also says
/// more than the box around the whole shape about which part is reached first.
fn core(shape: &dyn Shape) -> (&dyn Shape, f32) {
    /// The centre of a ball.
    static CENTRE: Ball = Ball { radius: 0.0 };
    if let Some(capsule) = shape.as_capsule() {
        return (&capsule.segment, capsule.radius);
    }
    match shape.as_ball() {
        Some(ball) => (&CENTRE, ball.radius),
        None => (shape, 0.0),
    }
}

#[cfg(all(test, dim3))]
mod tests;
