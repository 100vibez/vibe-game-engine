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
//! radius. So how far a ground is comes from here, and
//! so does whether there is one: the answer of the cast counts only for a collider that cannot
//! be measured. A shape made
//! of parts, as a mesh of triangles, is measured part by part: its closest point may be on
//! a wall beside the character. Of the parts, only those are measured that the shape can
//! reach first (issue #1405).

#[cfg(dim3)]
mod faces;
#[cfg(dim3)]
mod sunk;

use std::cell::RefCell;

use crate::rapier::geometry::{Ball, Collider, ColliderHandle, Shape};
use crate::rapier::math::{Pose, Real};
use crate::rapier::parry::bounding_volume::{Aabb, BoundingVolume};
#[cfg(dim3)]
use crate::rapier::parry::query::PointQuery;
use crate::rapier::parry::query::{ClosestPoints, QueryDispatcher};
use crate::rapier::parry::shape::CompositeShape;
use crate::rapier::pipeline::QueryPipeline;

use super::ground::{beside, is_in, Ground};
use super::Vector;
#[cfg(dim3)]
use faces::{Faces, Plane};
#[cfg(dim3)]
use sunk::Sunk;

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
    /// that the queries see.
    ///
    /// `sweep` is the ground that the cast of the library found. It counts only while its
    /// collider cannot be measured here: a cast misses a ground at some places, and finds one
    /// at others where there is none (issue #1418).
    pub(super) fn lowest(
        &self,
        queries: &QueryPipeline,
        mut sweep: Option<Ground>,
    ) -> Option<Ground> {
        let mut lowest = None;
        for (handle, collider) in queries.intersect_aabb_conservative(self.swept(&Pose::IDENTITY)) {
            let found = match self.onto(queries.dispatcher, handle, collider) {
                Found::Unknown => continue,
                Found::Nothing => None,
                Found::Ground(found) => Some(found),
            };
            sweep = sweep.filter(|sweep| sweep.collider != handle);
            lowest = first_of(lowest, found);
        }
        first_of(sweep, lowest)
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
    ) -> Found {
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
    ///
    /// A character that is deep in a mesh is told apart first ([`Sunk`]): what the measure says
    /// there is of the wrong side of a triangle, or of the lower side of a closed mesh.
    fn onto_parts(
        &self,
        (parts, pose): (&dyn CompositeShape, &Pose),
        dispatcher: &dyn QueryDispatcher,
        handle: ColliderHandle,
        near: &mut Vec<(f32, u32)>,
    ) -> Found {
        let mine = core(self.shape).0.compute_aabb(&self.moved(-self.skin));
        near.clear();
        #[cfg(dim3)]
        let mut sunk = Sunk::new(self);
        for part in parts.bvh().intersect_aabb(&self.swept(pose)) {
            parts.map_part_at(part, &mut |local, shape, _| {
                let pose = local.map_or(*pose, |local| *pose * *local);
                near.push((Pair::new(self, &pose, shape).earliest(&mine), part));
                #[cfg(dim3)]
                sunk.add(shape, &pose);
            });
        }
        #[cfg(dim3)]
        if let Some(ground) = sunk.ground(handle, self.skin) {
            return Found::Ground(ground);
        }
        near.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut lowest = Found::Nothing;
        for &(earliest, part) in near.iter() {
            if matches!(&lowest, Found::Ground(before) if before.distance <= earliest) {
                break;
            }
            parts.map_part_at(part, &mut |local, shape, _| {
                let pose = local.map_or(*pose, |local| *pose * *local);
                let found = Pair::new(self, &pose, shape).ground(dispatcher, handle);
                lowest = std::mem::replace(&mut lowest, Found::Nothing).or_first(found);
            });
        }
        lowest
    }
}

/// The mesh that a shape is deep in, with the way up onto it ([`Sunk`]).
#[cfg(dim3)]
pub(super) fn sunk_in(
    queries: &QueryPipeline,
    (shape, pose): (&dyn Shape, &Pose),
    skin: f32,
) -> Option<Ground> {
    let probe = Probe {
        shape,
        pose,
        skin,
        reach: 0.0,
    };
    let near = queries.intersect_aabb_conservative(probe.swept(&Pose::IDENTITY));
    let grounds = near.filter_map(|(handle, collider)| {
        let parts = collider.shape().as_composite_shape()?;
        let pose = collider.position();
        let mut sunk = Sunk::new(&probe);
        for part in parts.bvh().intersect_aabb(&probe.swept(pose)) {
            parts.map_part_at(part, &mut |local, shape, _| {
                sunk.add(shape, &local.map_or(*pose, |local| *pose * *local));
            });
        }
        sunk.ground(handle, skin)
    });
    grounds.fold(None, |lowest, ground| first_of(lowest, Some(ground)))
}

thread_local! {
    /// The parts near a shape with their earliest reach, kept from call to call so that a
    /// call needs no memory of its own.
    static NEAR: RefCell<Vec<(f32, u32)>> = const { RefCell::new(Vec::new()) };
}

/// What the measure says of a collider or a part of one.
pub(super) enum Found {
    /// The shape gets onto it here.
    Ground(Ground),
    /// It is beside the shape, or further down than the reach.
    Nothing,
    /// It cannot be measured: the library gives no closest points, as when the two intersect,
    /// or the search does not end.
    Unknown,
}

impl Found {
    /// What two parts of one ground say together: the ground that is reached first. One part
    /// that cannot be measured leaves the whole unknown while no other is a ground.
    fn or_first(self, other: Self) -> Self {
        match (self, other) {
            (Self::Ground(one), Self::Ground(other)) if other.distance < one.distance => {
                Self::Ground(other)
            }
            (Self::Ground(ground), _) | (_, Self::Ground(ground)) => Self::Ground(ground),
            (Self::Nothing, Self::Nothing) => Self::Nothing,
            _ => Self::Unknown,
        }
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

    /// Where the shape gets onto the part, if it is under the shape there. An edge that is as
    /// high as the middle of a round bottom is beside it, as a step that is too high to climb.
    ///
    /// Such an edge is outside the shape, in its skin at the most. A place over the middle and
    /// nearer to the axis than the side of the shape is in it: the shape is deep in the part.
    /// Then nothing is said here, and the sweep takes the shape up by a skin in a step.
    fn ground(&self, dispatcher: &dyn QueryDispatcher, collider: ColliderHandle) -> Found {
        let Probe {
            shape, pose, skin, ..
        } = *self.probe;
        match self.measured(dispatcher, collider) {
            Found::Ground(found) if beside(shape, pose, found.point, skin) => {
                if is_in(shape, pose, found.point) {
                    Found::Unknown
                } else {
                    Found::Nothing
                }
            }
            found => found,
        }
    }

    /// Where the shape gets onto the part. A triangle and a box are measured by the planes of
    /// their sides where that is the answer, and by the pieces of them near the shape when
    /// they have far corners.
    #[cfg(dim3)]
    fn measured(&self, dispatcher: &dyn QueryDispatcher, collider: ColliderHandle) -> Found {
        let faces = Faces::of(self.its, &self.pose, self.probe);
        let place = self.probe.pose.translation;
        match faces.plane(self.probe, self.mine, self.keep) {
            Plane::Ground(distance, normal, point) => {
                return Found::Ground(Ground {
                    collider,
                    distance,
                    normal,
                    point: place + point,
                })
            }
            Plane::TooFar => return Found::Nothing,
            Plane::Beside => {}
        }
        let Some(pieces) = faces.near(self.probe, self.mine, self.keep) else {
            return self.search(dispatcher, collider);
        };
        let pose = Pose::from_translation(place);
        let grounds = pieces.map(|piece| {
            let pair = Pair::new(self.probe, &pose, &piece);
            pair.search(dispatcher, collider)
        });
        match grounds.fold(Found::Nothing, Found::or_first) {
            Found::Nothing if self.is_in_a_box() => Found::Unknown,
            found => found,
        }
    }

    /// Whether the middle of the shape is in the part where the search starts, and the part is a
    /// box. A shape that is all inside a box touches none of its sides, and is in the ground
    /// for all that. A triangle has no inside.
    #[cfg(dim3)]
    fn is_in_a_box(&self) -> bool {
        let middle = self.probe.moved(-self.probe.skin).translation;
        let its = self.its.as_cuboid();
        its.is_some_and(|its| its.contains_point(&self.pose, middle))
    }

    /// Where the shape gets onto the part.
    #[cfg(dim2)]
    fn measured(&self, dispatcher: &dyn QueryDispatcher, collider: ColliderHandle) -> Found {
        self.search(dispatcher, collider)
    }

    /// Where the shape gets onto the part, by Newton's method on the distance of the two.
    /// The distance of two convex shapes is convex along a straight move, so a search that
    /// is over the place never passes it; one that starts in the skin goes up past it
    /// first. Unknown when the library gives no closest points (the two intersect, or it
    /// does not support the pair), and when the search does not end in its rounds.
    fn search(&self, dispatcher: &dyn QueryDispatcher, collider: ColliderHandle) -> Found {
        let pose = &self.pose;
        // The cast starts higher by the skin too.
        let mut down = -self.probe.skin;
        for _ in 0..ROUNDS {
            let at = self.probe.moved(down);
            let between = at.inv_mul(pose);
            let closest = dispatcher.closest_points(&between, self.mine, self.its, Real::MAX);
            let Ok(ClosestPoints::WithinMargin(on_mine, on_its)) = closest else {
                return Found::Unknown;
            };
            let in_its = on_its;
            let on_its = pose.transform_point(on_its);
            let on_mine = at.transform_point(on_mine);
            let apart = on_mine - on_its;
            let distance = apart.length();
            let normal = apart / distance;
            if normal.y.is_nan() {
                return Found::Unknown;
            }
            if normal.y <= LEAST_FALL {
                return Found::Nothing;
            }
            let exact = rounding(on_mine.abs().max(on_its.abs()).max(in_its.abs()));
            let left = distance - self.keep;
            let step = left / normal.y;
            down += step;
            if down > self.probe.reach {
                return Found::Nothing;
            }
            // What is rounded is the distance. A step on a steep part is many times the rest
            // of the distance, and would never be as small as the rounding.
            if left.abs() <= exact {
                let point = on_its + normal * self.its_radius;
                return Found::Ground(Ground {
                    collider,
                    distance: down,
                    normal,
                    point,
                });
            }
        }
        Found::Unknown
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
