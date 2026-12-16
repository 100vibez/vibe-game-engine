//! Contacts that start with force, from the contact-force reports of the library
//! (REQ-PHYS-032).
//!
//! A collider that asks for them has the contact-force events of the library on, with its
//! threshold of impulse as the threshold of the library. The library compares the force of
//! a pair, its impulse divided by the step, with that threshold, so it reports every pair
//! whose impulse is above it for any step of up to one second. The impulse itself is then
//! compared here.

use std::collections::HashMap;

use vibe_core::ecs::{Entity, EventWriter};

use crate::components::Collider as ColliderComponent;
use crate::events::ContactImpact;
use crate::rapier::math::{Pose, Vector};
use crate::rapier::prelude::*;
use crate::world::PhysicsWorld;

/// A pair of colliders, in the order of the library.
type Pair = (ColliderHandle, ColliderHandle);

/// The velocities of the dynamic bodies that were awake, before the step. A dynamic body
/// that is not in it was asleep, so at rest.
pub(crate) type VelocitiesBefore = HashMap<RigidBodyHandle, RigidBodyVelocity<Real>>;

/// A pair whose impulse in the step was above its threshold.
pub(crate) struct Pressed {
    pair: Pair,
    bodies: (Option<RigidBodyHandle>, Option<RigidBodyHandle>),
    impulse: Real,
    point: Vector,
    normal: Vector,
}

/// Gives the collider of an entity the reports of the library that its component asks for,
/// and keeps the set of colliders that ask.
pub(crate) fn follow(world: &mut PhysicsWorld, entity: Entity, from: &ColliderComponent) {
    let Some(handle) = world.entity_to_collider.get(&entity).copied() else {
        return;
    };
    let Some(collider) = world.colliders.get_mut(handle) else {
        return;
    };
    let mut events = ActiveEvents::COLLISION_EVENTS;
    if from.impact_events {
        events |= ActiveEvents::CONTACT_FORCE_EVENTS;
        world.impact_colliders.insert(handle);
    } else {
        world.impact_colliders.remove(&handle);
    }
    collider.set_active_events(events);
    // `max` also turns a threshold that is not a number into zero.
    collider.set_contact_force_event_threshold(from.impact_threshold.max(0.0));
}

/// The velocities of the dynamic bodies that are awake, when a collider asks for impacts.
pub(crate) fn velocities_before(world: &PhysicsWorld) -> VelocitiesBefore {
    if world.impact_colliders.is_empty() {
        return VelocitiesBefore::new();
    }
    let awake = world.island_manager.active_bodies();
    awake
        .filter_map(|handle| {
            let body = world.bodies.get(handle)?;
            body.is_dynamic().then(|| (handle, *body.vels()))
        })
        .collect()
}

/// What a report of the library gives, when the impulse of the pair is above its threshold.
pub(crate) fn pressed(colliders: &ColliderSet, pair: &ContactPair) -> Option<Pressed> {
    let threshold = threshold_of(colliders, pair.collider1);
    let threshold = threshold.min(threshold_of(colliders, pair.collider2));
    let impulse = pair.total_impulse_magnitude();
    if impulse <= threshold {
        return None;
    }
    let (first, second) = (
        colliders.get(pair.collider1)?,
        colliders.get(pair.collider2)?,
    );
    let (manifold, contact) = strongest(pair)?;
    let on_first = pose_of(first, manifold.subshape_pos1()) * contact.local_p1;
    let on_second = pose_of(second, manifold.subshape_pos2()) * contact.local_p2;
    Some(Pressed {
        pair: (pair.collider1, pair.collider2),
        bodies: (first.parent(), second.parent()),
        impulse,
        point: (on_first + on_second) * 0.5,
        normal: manifold.data.normal,
    })
}

/// The threshold of a collider; the largest number for one that does not ask.
fn threshold_of(colliders: &ColliderSet, handle: ColliderHandle) -> Real {
    let asks = |collider: &&Collider| {
        let events = collider.active_events();
        events.contains(ActiveEvents::CONTACT_FORCE_EVENTS)
    };
    let collider = colliders.get(handle).filter(asks);
    collider.map_or(Real::MAX, Collider::contact_force_event_threshold)
}

/// The contact of the pair with the largest impulse, with its manifold.
fn strongest(pair: &ContactPair) -> Option<(&ContactManifold, &TrackedContact<ContactData>)> {
    let contacts = pair.solver_manifolds().iter().flat_map(|manifold| {
        let points = manifold.points.iter();
        points.map(move |contact| (manifold, contact))
    });
    contacts.max_by(|(_, one), (_, other)| one.data.impulse.total_cmp(&other.data.impulse))
}

/// The pose of a collider, or of the part of it that a contact is on.
fn pose_of(collider: &Collider, part: Option<&Pose>) -> Pose {
    let pose = *collider.position();
    part.map_or(pose, |part| pose * *part)
}

/// Sends a `ContactImpact` for each pair that is above its threshold in this step and was
/// not in the step before, and keeps the pairs that are.
pub(crate) fn send(
    world: &mut PhysicsWorld,
    pressed: Vec<Pressed>,
    before: &VelocitiesBefore,
    impacts: &mut EventWriter<ContactImpact>,
) {
    let last = std::mem::take(&mut world.pressed);
    for pressed in pressed {
        if !last.contains(&pressed.pair) {
            if let Some(impact) = impact(world, &pressed, before) {
                impacts.send(impact);
            }
        }
        world.pressed.insert(pressed.pair);
    }
}

/// The event of a pair. `None` when the entity of a collider is gone.
fn impact(
    world: &PhysicsWorld,
    pressed: &Pressed,
    before: &VelocitiesBefore,
) -> Option<ContactImpact> {
    let entity_a = world.collider_entity(pressed.pair.0)?;
    let entity_b = world.collider_entity(pressed.pair.1)?;
    let velocity = |body| velocity_before(world, body, pressed.point, before);
    let closing = velocity(pressed.bodies.0) - velocity(pressed.bodies.1);
    Some(ContactImpact {
        entity_a,
        entity_b,
        point: pressed.point,
        normal: pressed.normal,
        impulse: pressed.impulse,
        relative_speed: closing.dot(pressed.normal),
    })
}

/// The velocity of a point of a body before the step. A body that is not dynamic is moved
/// only by the game, so its velocity in the step is that of now; no body, none.
fn velocity_before(
    world: &PhysicsWorld,
    handle: Option<RigidBodyHandle>,
    point: Vector,
    before: &VelocitiesBefore,
) -> Vector {
    let Some((handle, body)) = handle.and_then(|handle| Some((handle, world.bodies.get(handle)?)))
    else {
        return Vector::ZERO;
    };
    if !body.is_dynamic() {
        return body.velocity_at_point(point);
    }
    let velocity = before.get(&handle);
    velocity.map_or(Vector::ZERO, |velocity| {
        velocity.velocity_at_point(point, body.center_of_mass())
    })
}
