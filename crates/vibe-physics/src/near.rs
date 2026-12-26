//! Casts of a shape against a large collider, or from far away (issue #1401).
//!
//! The library searches with the corners of the two shapes in `f32`. Where a corner is tens of
//! metres away, too few digits are left for the place of the contact: a cast against a wall of
//! 100 m is off by centimetres, and some find no wall. So the library gets the piece of a box or
//! of a triangle that is near the way of the cast, and a cast that starts far from the collider
//! starts near it.
//!
//! The dispatcher of the queries is the one place that every cast goes through, those of the
//! character controller of the library too, and it is called for each collider and for each part
//! of a mesh.

mod pieces;

use crate::rapier::math::{Pose, Real, Vector};
use crate::rapier::parry::bounding_volume::{Aabb, BoundingVolume};
use crate::rapier::parry::query::details::ShapeCastOptions;
use crate::rapier::parry::query::{
    details, ClosestPoints, Contact, DefaultQueryDispatcher, NonlinearRigidMotion, QueryDispatcher,
    ShapeCastHit, ShapeDistance, ShapeIntersection, Unsupported,
};
use crate::rapier::parry::shape::{Shape, SupportMap};

use pieces::Piece;

/// How far around the way of a cast a collider is kept, in metres, and how far from a collider a
/// cast starts. So the piece for a short cast is 16 m wide, and the sides that a cut makes are
/// this far from the shape.
const ROOM: Real = 8.0;

/// The same for the second search, which starts just before the hit of the first and gives the
/// place of the contact.
const CLOSE: Real = 0.25;

/// The cosine of the angle between the normal that the search gives and that of a side, up to
/// which the shape touches the side: a quarter of a degree.
const AT_A_SIDE: Real = 0.999_99;

/// The dispatcher of the library, with casts as this module makes them.
pub(crate) struct Near;

/// What the queries of a world use.
pub(crate) static NEAR: Near = Near;

/// A shape that moves: its pose against the collider, its speed, itself and the settings.
#[derive(Clone, Copy)]
struct Cast<'a> {
    pose: Pose,
    speed: Vector,
    shape: &'a dyn Shape,
    options: ShapeCastOptions,
}

/// A part of a cast: from when to when, and a box around what the shape comes near in that
/// time.
struct Way {
    start: Real,
    end: Real,
    bounds: Aabb,
}

type Hit = Result<Option<ShapeCastHit>, Unsupported>;

impl Cast<'_> {
    /// The cast against `collider`, or against the pieces of it that are near the way.
    fn against(&self, collider: &dyn Shape) -> Hit {
        let bounds = collider.compute_local_aabb();
        let length = self.speed.length();
        let is_short = self.options.max_time_of_impact * length <= 2.0 * CLOSE;
        let is_small = bounds.half_extents().max_element() <= ROOM;
        if (is_short && is_small) || length <= 0.0 || !length.is_finite() {
            return self.whole(collider);
        }
        if is_short {
            let end = self.options.max_time_of_impact;
            return self.near(collider, &self.way((0.0, end), 0.0, CLOSE));
        }
        let Some((start, end)) = self.meeting(&bounds) else {
            return Ok(None);
        };
        let Some(far) = self.near(collider, &self.way((start, end), ROOM / length, ROOM))? else {
            return Ok(None);
        };
        let hit = far.time_of_impact;
        let close = self.way((hit, hit), CLOSE / length, CLOSE);
        let is_before = |near: &ShapeCastHit| near.time_of_impact > close.start;
        let near = self.near(collider, &close)?;
        Ok(near
            .filter(|near| close.start == 0.0 || is_before(near))
            .or(Some(far)))
    }

    /// The cast against the piece of `collider` in the box of `way`.
    fn near(&self, collider: &dyn Shape, way: &Way) -> Hit {
        let whole = || {
            let hit = self.from(way, Vector::ZERO).whole(collider)?;
            Ok(hit.map(|hit| way.hit(hit, Vector::ZERO)))
        };
        let Some(shape) = self.shape.as_support_map() else {
            return whole();
        };
        let on = |piece: &dyn Piece, centre| {
            let hit = self.from(way, centre).on(piece, shape);
            hit.map(|hit| way.hit(hit, centre))
        };
        if let Some(cuboid) = collider.as_cuboid() {
            let Some((piece, centre)) = pieces::of_box(cuboid, &way.bounds) else {
                return Ok(None);
            };
            let hit = on(&piece, centre);
            // A shape deep in the box can be nearest to a side that only the cut made.
            let is_cut = |hit: &ShapeCastHit| pieces::is_cut(cuboid, (&piece, centre), hit.normal1);
            return hit.filter(is_cut).map_or(Ok(hit), |_| whole());
        }
        #[cfg(dim3)]
        let flat = collider.as_triangle();
        #[cfg(dim3)]
        let flat = flat.map(|triangle| pieces::of_triangle(triangle, &way.bounds));
        #[cfg(dim2)]
        let flat = collider.as_segment();
        #[cfg(dim2)]
        let flat = flat.map(|segment| pieces::of_segment(segment, &way.bounds));
        if let Some(piece) = flat {
            return Ok(piece.and_then(|(piece, centre)| on(&piece, centre)));
        }
        whole()
    }

    /// The part of the cast in `way`, in a frame whose origin is at `centre`.
    fn from(&self, way: &Way, centre: Vector) -> Self {
        let mut part = *self;
        part.pose.translation += self.speed * way.start - centre;
        part.options.max_time_of_impact = way.end - way.start;
        part
    }

    fn whole(&self, collider: &dyn Shape) -> Hit {
        let Self {
            pose,
            speed,
            shape,
            options,
        } = *self;
        DefaultQueryDispatcher.cast_shapes(&pose, speed, collider, shape, options)
    }

    /// The cast against a piece.
    ///
    /// The search of the library is exact to about a millimetre. Where it ends at a side of the
    /// piece, the normal of the side is known, and with it the place of the contact.
    fn on(&self, piece: &dyn Piece, shape: &dyn SupportMap) -> Option<ShapeCastHit> {
        let (pose, options) = (&self.pose, self.options);
        let mut hit =
            details::cast_shapes_support_map_support_map(pose, self.speed, piece, shape, options)?;
        let side = piece.side(hit.normal1);
        let side = side.filter(|(normal, _)| normal.dot(hit.normal1) >= AT_A_SIDE);
        let Some((normal, height)) = side else {
            return Some(hit);
        };
        hit.normal1 = normal;
        hit.normal2 = pose.rotation.inverse() * -normal;
        let closing = -normal.dot(self.speed);
        if closing > 0.0 && hit.time_of_impact > 0.0 {
            let lowest = shape.support_point(pose, -normal);
            let gap = normal.dot(lowest) - height - options.target_distance;
            let time = (gap / closing).max(0.0);
            // A shape that leans over an edge has its lowest point beside the side.
            if piece.is_over(normal, lowest + self.speed * time) {
                hit.time_of_impact = time;
            }
        }
        Some(hit)
    }

    /// From when to when the box around the shape meets `bounds`, the box around the collider.
    /// `None` when it never does.
    fn meeting(&self, bounds: &Aabb) -> Option<(Real, Real)> {
        let mine = self.shape.compute_aabb(&self.pose);
        let keep = self.options.target_distance;
        // The boxes are rounded. A wider one only makes the way longer.
        let slack = keep + 0.01 + 4.0 * Real::EPSILON * bounds.half_extents().max_element();
        let sum = Aabb::new(bounds.mins - mine.maxs, bounds.maxs - mine.mins).loosened(slack);
        let (mut start, mut end) = (0.0, self.options.max_time_of_impact);
        for (speed, (min, max)) in (self.speed.to_array().into_iter())
            .zip(sum.mins.to_array().into_iter().zip(sum.maxs.to_array()))
        {
            if speed == 0.0 && (min > 0.0 || max < 0.0) {
                return None;
            }
            if speed == 0.0 {
                continue;
            }
            let (one, other) = (min / speed, max / speed);
            start = one.min(other).max(start);
            end = one.max(other).min(end);
        }
        (start <= end).then_some((start, end))
    }

    /// The part of the cast from `more` before one time to `more` after another, with `room`
    /// around the shape.
    fn way(&self, (from, to): (Real, Real), more: Real, room: Real) -> Way {
        let start = (from - more).max(0.0);
        let end = (to + more).min(self.options.max_time_of_impact);
        let mine = self.shape.compute_aabb(&self.pose);
        let at = |time: Real| {
            let by = self.speed * time;
            Aabb::new(mine.mins + by, mine.maxs + by)
        };
        let bounds = at(start).merged(&at(end));
        let bounds = bounds.loosened(self.options.target_distance + room);
        Way { start, end, bounds }
    }
}

impl Way {
    /// A hit on a piece whose frame is at `centre`, as one of the whole cast.
    fn hit(&self, mut hit: ShapeCastHit, centre: Vector) -> ShapeCastHit {
        hit.time_of_impact += self.start;
        hit.witness1 += centre;
        hit
    }
}

impl QueryDispatcher for Near {
    fn cast_shapes(
        &self,
        pos12: &Pose,
        local_vel12: Vector,
        g1: &dyn Shape,
        g2: &dyn Shape,
        options: ShapeCastOptions,
    ) -> Hit {
        let is_convex = g1.as_support_map().is_some();
        if let Some(parts) = g1.as_composite_shape().filter(|_| !is_convex) {
            return Ok(details::cast_shapes_composite_shape_shape(
                self,
                pos12,
                local_vel12,
                parts,
                g2,
                options,
            ));
        }
        let cast = Cast {
            pose: *pos12,
            speed: local_vel12,
            shape: g2,
            options,
        };
        // Without a piece, a long cast in two searches is not better than that of the library,
        // and at some places worse.
        if pieces::can_be_cut(g1) && g2.as_support_map().is_some() {
            cast.against(g1)
        } else {
            cast.whole(g1)
        }
    }

    fn intersection_test(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
    ) -> Result<ShapeIntersection, Unsupported> {
        DefaultQueryDispatcher.intersection_test(pos12, g1, g2)
    }

    fn distance(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
    ) -> Result<ShapeDistance, Unsupported> {
        DefaultQueryDispatcher.distance(pos12, g1, g2)
    }

    fn contact(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        prediction: Real,
    ) -> Result<Option<Contact>, Unsupported> {
        DefaultQueryDispatcher.contact(pos12, g1, g2, prediction)
    }

    fn closest_points(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        max_dist: Real,
    ) -> Result<ClosestPoints, Unsupported> {
        DefaultQueryDispatcher.closest_points(pos12, g1, g2, max_dist)
    }

    fn cast_shapes_nonlinear(
        &self,
        motion1: &NonlinearRigidMotion,
        g1: &dyn Shape,
        motion2: &NonlinearRigidMotion,
        g2: &dyn Shape,
        start_time: Real,
        end_time: Real,
        stop_at_penetration: bool,
    ) -> Hit {
        DefaultQueryDispatcher.cast_shapes_nonlinear(
            motion1,
            g1,
            motion2,
            g2,
            start_time,
            end_time,
            stop_at_penetration,
        )
    }
}

#[cfg(all(test, dim3))]
mod tests;

#[cfg(all(test, dim2))]
#[path = "near/tests_2d.rs"]
mod tests;
