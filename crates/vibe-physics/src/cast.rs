//! Casts of a shape against a convex collider or the parts of a mesh (issues #1401 and #1489).
//!
//! The library searches in `f32`. Where a collider is tens of metres large, too few digits are
//! left for the place of the contact: a cast against a wall of 100 m is off by centimetres, and
//! some find no wall. So the search is done here, in `f64` ([`search`]).
//!
//! The dispatcher of the queries is the one place that every cast goes through, those of the
//! character controller of the library too, and it is called for each collider and for each part
//! of a mesh.

mod exact;
mod heights;
#[cfg(dim3)]
mod mesh;
mod nearest;
mod search;
mod whole;

use crate::rapier::math::{Pose, Real, Vector};
use crate::rapier::parry::query::details::ShapeCastOptions;
use crate::rapier::parry::query::{
    details, ClosestPoints, Contact, DefaultQueryDispatcher, NonlinearRigidMotion, QueryDispatcher,
    ShapeCastHit, ShapeCastStatus, ShapeDistance, ShapeIntersection, Unsupported,
};
use crate::rapier::parry::shape::Shape;

use search::{Found, Pair};

/// The dispatcher of the library, with casts as this module makes them.
pub(crate) struct Dispatcher;

/// What the queries of a world use.
pub(crate) static DISPATCHER: Dispatcher = Dispatcher;

/// A way that comes nearer to a side by no more than this part of its length goes along the
/// side. A character slides along what it met, and the way it has then is parallel to the side
/// only as far as `f32` goes: taken as a way into the side, it would stop the character.
const ALONG: Real = 4.0 * Real::EPSILON;

type Hit = Result<Option<ShapeCastHit>, Unsupported>;

/// The cast of `shape`, at `pose` in the frame of `collider`. [`Unsupported`] where the library
/// has to make it: for a shape that is not convex, and for one that is deep in the collider.
fn cast(
    collider: &dyn Shape,
    (shape, pose): (&dyn Shape, &Pose),
    speed: Vector,
    options: ShapeCastOptions,
) -> Hit {
    if !speed.is_finite() || speed == Vector::ZERO {
        return Err(Unsupported);
    }
    let pair = Pair::new(collider, shape, pose).ok_or(Unsupported)?;
    let limits = (options.target_distance, options.max_time_of_impact);
    let contact = match pair.cast(speed, limits) {
        Found::Nothing => return Ok(None),
        Found::Unknown => return Err(Unsupported),
        Found::Hit(contact) => contact,
        Found::AtStart(contact) => {
            let contact = contact.ok_or(Unsupported)?;
            let closing = -contact.normal.dot(speed);
            if closing <= ALONG * speed.length() && !options.stop_at_penetration {
                return Ok(None);
            }
            contact
        }
    };
    let is_too_near = contact.time == 0.0 && contact.distance < options.target_distance.into();
    Ok(Some(ShapeCastHit {
        time_of_impact: contact.time as Real,
        normal1: contact.normal,
        normal2: pose.rotation.inverse() * -contact.normal,
        witness1: contact.on_collider,
        witness2: contact.on_shape,
        status: if is_too_near {
            ShapeCastStatus::PenetratingOrWithinTargetDist
        } else {
            ShapeCastStatus::Converged
        },
        subshape1: 0,
        subshape2: 0,
    }))
}

impl QueryDispatcher for Dispatcher {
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
            let hit = details::cast_shapes_composite_shape_shape(
                self,
                pos12,
                local_vel12,
                parts,
                g2,
                options,
            );
            // Of the triangles of a mesh that the shape lies in at its start, the one that
            // it lies in most (REQ-PHYS-018, Notes).
            #[cfg(dim3)]
            let hit = mesh::first_hit(self, (g1, parts), (g2, pos12), local_vel12, options, hit);
            return Ok(hit);
        }
        // A grid of heights is searched triangle by triangle (REQ-PHYS-046).
        if let Some(field) = g1.as_heightfield() {
            return Ok(heights::cast(field, (g2, pos12), local_vel12, options));
        }
        cast(g1, (g2, pos12), local_vel12, options).or_else(|Unsupported| {
            DefaultQueryDispatcher.cast_shapes(pos12, local_vel12, g1, g2, options)
        })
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
#[path = "cast/tests_2d.rs"]
mod tests;
