//! A character and the one-way colliders: its queries see a one-way collider only where it
//! holds the character, and a character that asks for a drop passes through the one-way
//! ground under it.

use std::collections::HashMap;

use glam::Vec2;

use crate::character::{Body, CharacterMotion, CharacterState};
use crate::rapier::geometry::{Collider, ColliderHandle, Shape};
use crate::rapier::math::Pose;
use crate::world::PhysicsWorld;

use super::{holds, TOLERANCE};

/// How much deeper than the tolerance, in units of the world, a drop takes a character into
/// the ground, so that the step after it does not count it as on the solid side.
const DROP_MARGIN: f32 = 0.001;

/// Which colliders the queries of a character see, from where it is when the step starts.
pub(crate) struct Holds<'a> {
    normals: &'a HashMap<ColliderHandle, Vec2>,
    shape: &'a dyn Shape,
    pose: Pose,
    pass: bool,
}

impl<'a> Holds<'a> {
    /// What the queries of the character of `body` see in its step.
    pub(crate) fn character(world: &'a PhysicsWorld, body: &'a Body) -> Self {
        Self {
            normals: &world.one_way,
            shape: body.shape.as_ref(),
            pose: body.start,
            pass: body.pass,
        }
    }

    /// Whether the queries see a collider: any collider that is not one-way, and a one-way
    /// collider that holds the character.
    pub(crate) fn admits(&self, handle: ColliderHandle, collider: &Collider) -> bool {
        let Some(normal) = self.normals.get(&handle) else {
            return true;
        };
        let platform = (collider.shape(), collider.position());
        !self.pass && holds(platform, *normal, (self.shape, &self.pose), Vec2::ZERO)
    }
}

/// The body of a character and its state before the step, for a step that drops when the
/// game asked for a drop and the character stands on one-way ground: no one-way collider
/// holds it in the step, and it starts to fall from where it stands.
pub(crate) fn drop_through(
    world: &PhysicsWorld,
    mut body: Body,
    wish: &CharacterMotion,
    state: Option<&CharacterState>,
) -> (Body, CharacterState) {
    let mut before = state.copied().unwrap_or_default();
    let ground = before
        .ground
        .and_then(|ground| world.collider_handle(ground));
    let on_one_way = ground.is_some_and(|handle| world.one_way.contains_key(&handle));
    if wish.drop && before.grounded && on_one_way {
        body.pass = true;
        body.drop = true;
        before.grounded = false;
        before.vertical_speed = 0.0;
    }
    (body, before)
}

/// The rise of a character in a step: in the step of a drop, at least so far down that the
/// character is in the one-way ground that it stood on, more than the tolerance deep, so
/// that the steps after it let it fall on through.
pub(crate) fn drop_rise(body: &Body, rise: f32, skin: f32) -> f32 {
    if body.drop {
        rise.min(-(skin + TOLERANCE + DROP_MARGIN))
    } else {
        rise
    }
}
