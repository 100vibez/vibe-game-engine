//! A character pushes the dynamic bodies that it runs into (REQ-PHYS-023).
//!
//! The library has a push of its own, from the part of the move that is left after the
//! contact. A character that pushes a box touches it again in each step with little of its
//! move left, so the box got half the speed of the character. This push is from the
//! velocity that the character wants, as two bodies that meet without bouncing.

use crate::rapier::control::CharacterCollision;
use crate::rapier::dynamics::{RigidBodyHandle, RigidBodySet};
use crate::rapier::geometry::ColliderSet;

use super::Vector;

/// Gives each dynamic body that the character with `mass` ran into the impulse that makes
/// its point of contact move away at the `velocity` of the character, as far as their two
/// masses allow. A body is pushed once in a step.
pub(super) fn push(
    (bodies, colliders): (&mut RigidBodySet, &ColliderSet),
    hits: &[CharacterCollision],
    velocity: Vector,
    mass: f32,
) {
    let mut pushed: Vec<RigidBodyHandle> = Vec::new();
    for hit in hits {
        let parent = colliders
            .get(hit.handle)
            .and_then(|collider| collider.parent());
        let Some(handle) = parent.filter(|handle| !pushed.contains(handle)) else {
            continue;
        };
        let Some(body) = bodies.get_mut(handle).filter(|body| body.is_dynamic()) else {
            continue;
        };
        // The normal of the contact points out of the body, towards the character.
        let into = -hit.hit.normal1;
        let point = hit.hit.witness1;
        let closing = (velocity - body.velocity_at_point(point)).dot(into);
        if closing <= 0.0 {
            continue;
        }
        let shared = body.mass() * mass / (body.mass() + mass);
        body.apply_impulse_at_point(into * closing * shared, point, true);
        pushed.push(handle);
    }
}
