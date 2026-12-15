//! The bodies of the simulation and the one-way colliders: a hook of the library drops the
//! contacts of a step between a one-way collider and a body that it does not hold.
//!
//! Three things of the library shape the hook:
//!
//! - It stops a fast body at a fixed collider that the body would pass in a step, by a sweep
//!   that asks the filter of pairs only. So the filter lets a one-way collider touch a body
//!   only while the middle of the body is on the solid side of it, and the contacts decide
//!   the rest.
//! - It finds the contacts of a body that moves towards a collider only once the body is in
//!   it, by up to its move in a step. So a body counts as on the solid side also when it was
//!   there before its last move: where it is, less its velocity times the step.
//! - The solver lets a body that landed stay in what holds it for a few steps, deeper than
//!   the tolerance. So a pair that was held stays held while it has contacts that push the
//!   body out of the solid side. The mark is in the data of the contacts of the pair, which
//!   the library drops with them.

use std::collections::{HashMap, HashSet};

use glam::Vec2;

use crate::rapier::dynamics::{RigidBodyHandle, RigidBodySet};
use crate::rapier::geometry::{Collider, ColliderHandle, ColliderSet, Shape, SolverFlags};
use crate::rapier::math::Pose;
use crate::rapier::pipeline::{ContactModificationContext, PairFilterContext, PhysicsHooks};

use super::{faces, holds};

/// The mark of a pair of contacts that the one-way collider held in the step before.
const HELD: u32 = 1;

/// The hook of the step in 2D: the one-way colliders and the bodies that pass them.
pub(crate) struct OneWayHooks<'a> {
    /// The normal of each one-way collider, in its frame.
    pub normals: &'a HashMap<ColliderHandle, Vec2>,
    /// The bodies that no one-way collider holds.
    pub passing: &'a HashSet<RigidBodyHandle>,
    /// The length of the step, in seconds.
    pub step: f32,
}

/// A pair of a one-way collider and another collider.
struct Pair<'a> {
    platform: &'a Collider,
    other: &'a Collider,
    /// The normal of the platform, in its frame.
    normal: Vec2,
    /// Whether the platform is the first collider of the pair, whose contact normal points
    /// out of it.
    first: bool,
    /// How far the body of the other collider moved in the last step.
    moved: Vec2,
    /// Whether the body of the other collider passes one-way colliders.
    passes: bool,
}

/// The colliders of a pair, and their bodies.
type Handles = ([ColliderHandle; 2], [Option<RigidBodyHandle>; 2]);

impl OneWayHooks<'_> {
    /// The pair of two colliders, when one of them is one-way.
    fn pair<'c>(
        &self,
        (bodies, colliders): (&'c RigidBodySet, &'c ColliderSet),
        ([one, two], [body1, body2]): Handles,
    ) -> Option<Pair<'c>> {
        let (platform, normal, other, body, first) = match self.normals.get(&one) {
            Some(normal) => (one, *normal, two, body2, true),
            None => (two, *self.normals.get(&two)?, one, body1, false),
        };
        let moving = body.and_then(|body| bodies.get(body));
        Some(Pair {
            platform: colliders.get(platform)?,
            other: colliders.get(other)?,
            normal,
            first,
            moved: moving.map_or(Vec2::ZERO, |body| body.linvel() * self.step),
            passes: body.is_some_and(|body| self.passing.contains(&body)),
        })
    }
}

impl PhysicsHooks for OneWayHooks<'_> {
    fn filter_contact_pair(&self, context: &PairFilterContext) -> Option<SolverFlags> {
        let sets = (context.bodies, context.colliders);
        let handles = (
            [context.collider1, context.collider2],
            [context.rigid_body1, context.rigid_body2],
        );
        let touches = self.pair(sets, handles).is_none_or(|pair| {
            !pair.passes && faces(place(pair.platform), pair.normal, place(pair.other))
        });
        touches.then_some(SolverFlags::COMPUTE_RIGID_IMPULSES)
    }

    fn modify_solver_contacts(&self, context: &mut ContactModificationContext) {
        let sets = (context.bodies, context.colliders);
        let handles = (
            [context.collider1, context.collider2],
            [context.rigid_body1, context.rigid_body2],
        );
        let Some(pair) = self.pair(sets, handles) else {
            return;
        };
        let Some(manifold) = context.rigid_mut() else {
            return;
        };
        let out = pair
            .platform
            .position()
            .rotation
            .transform_vector(pair.normal);
        let towards_other = if pair.first {
            *manifold.normal
        } else {
            -*manifold.normal
        };
        let touching = !manifold.solver_contacts.is_empty();
        let kept = *manifold.user_data == HELD && touching;
        let held = !pair.passes
            && towards_other.dot(out) > 0.0
            && (kept
                || holds(
                    place(pair.platform),
                    pair.normal,
                    place(pair.other),
                    pair.moved,
                ));
        if held {
            *manifold.user_data = if touching { HELD } else { 0 };
        } else {
            manifold.solver_contacts.clear();
            *manifold.user_data = 0;
        }
    }
}

/// The shape of a collider and where it is.
fn place(collider: &Collider) -> (&dyn Shape, &Pose) {
    (collider.shape(), collider.position())
}
