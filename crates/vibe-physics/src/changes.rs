//! What the game changes after a body or a collider exists reaches the library
//! (REQ-PHYS-004).
//!
//! The simulation writes `Transform` and `Velocity` itself after every step, so a change
//! of the component is not always a change by the game. Physics keeps the values it saw or
//! wrote last, and a component with other values was changed by the game.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use crate::rapier::dynamics::{RigidBody, RigidBodyBuilder, RigidBodyType as LibraryBodyType};
use crate::rapier::math::Pose;
use glam::{Quat, Vec3};
use vibe_core::components::Transform;
use vibe_core::ecs::{Changed, Entity, Query, ResMut};

use crate::components::{Collider, CollisionGroups, Velocity};
use crate::order::by_entity;
use crate::place::{place_of, Nodes};
use crate::sync::{bring_collider_in_line, pose, relative_pose};
use crate::world::PhysicsWorld;

/// The `Transform` of an entity as physics saw it or wrote it last.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Seen {
    position: Vec3,
    rotation: Quat,
    scale: Vec3,
}

impl Seen {
    pub(crate) fn of(transform: &Transform) -> Self {
        Self {
            position: transform.position,
            rotation: transform.rotation,
            scale: transform.scale,
        }
    }
}

/// Moves the body or the collider of an entity whose `Transform` the game changed, and
/// gives its collider the new scale.
///
/// - A body that is kinematic by position moves there in the next step and pushes what is
///   in its way.
/// - Any other body is put at the new pose.
/// - A collider without a body is put at the new pose.
///
/// A `Transform` that only the simulation wrote causes no write to the library.
pub fn sync_changed_transforms(
    mut world: ResMut<PhysicsWorld>,
    changed: Query<
        (
            Entity,
            &Transform,
            Option<&Collider>,
            Option<&CollisionGroups>,
        ),
        Changed<Transform>,
    >,
    nodes: Nodes,
) {
    for (entity, transform, collider, groups) in by_entity(changed.iter(), |found| found.0) {
        if !world.knows(entity) {
            continue;
        }
        let now = Seen::of(transform);
        let before = world.seen.insert(entity, now);
        if before == Some(now) {
            continue;
        }
        let place = place_of(entity, &nodes);
        let same_pose =
            before.is_some_and(|b| b.position == now.position && b.rotation == now.rotation);
        if !same_pose {
            let relative = collider.map_or(Pose::IDENTITY, |c| relative_pose(c, &place));
            move_to(&mut world, entity, pose(&place), relative);
        }
        let same_scale = before.is_some_and(|b| b.scale == now.scale);
        if let (false, Some(collider)) = (same_scale, collider) {
            bring_collider_in_line(&mut world, entity, (collider, groups), &place);
        }
    }
}

fn move_to(world: &mut PhysicsWorld, entity: Entity, pose: Pose, relative: Pose) {
    let body = world.entity_to_body.get(&entity).copied();
    if let Some(body) = body.and_then(|handle| world.bodies.get_mut(handle)) {
        if body.body_type() == LibraryBodyType::KinematicPositionBased {
            body.set_next_kinematic_position(pose);
        } else {
            body.set_position(pose, true);
            #[cfg(dim3)]
            if relative != Pose::IDENTITY {
                move_collider_to(world, entity, pose * relative);
            }
        }
        return;
    }
    let collider = world.entity_to_collider.get(&entity).copied();
    if let Some(collider) = collider.and_then(|handle| world.colliders.get_mut(handle)) {
        collider.set_position(pose * relative);
    }
    #[cfg(dim3)]
    if let (true, Some(handle)) = (relative != Pose::IDENTITY, world.collider_handle(entity)) {
        world.refresh_query_collider(handle);
    }
}

#[cfg(dim3)]
fn move_collider_to(world: &mut PhysicsWorld, entity: Entity, pose: Pose) {
    if let Some(handle) = world.collider_handle(entity) {
        if let Some(collider) = world.colliders.get_mut(handle) {
            collider.set_position(pose);
        }
        world.refresh_query_collider(handle);
    }
}

/// Gives the body of an entity the `Velocity` that the game changed.
///
/// A `Velocity` that only the simulation wrote causes no write to the library. A
/// `Velocity` of zero that is added to an entity whose body exists already changes
/// nothing: it is there to be read.
pub fn sync_changed_velocities(
    mut world: ResMut<PhysicsWorld>,
    changed: Query<(Entity, &Velocity), Changed<Velocity>>,
) {
    for (entity, velocity) in by_entity(changed.iter(), |found| found.0) {
        if !world.entity_to_body.contains_key(&entity) {
            continue;
        }
        let before = world.seen_velocities.insert(entity, velocity.clone());
        let by_the_game = match before {
            Some(before) => before != *velocity,
            None => *velocity != Velocity::default(),
        };
        let body = world.entity_to_body.get(&entity).copied();
        let body = body.and_then(|handle| world.bodies.get_mut(handle));
        if let (true, Some(body)) = (by_the_game, body) {
            set_velocity(body, velocity);
        }
    }
}

fn set_velocity(body: &mut RigidBody, velocity: &Velocity) {
    body.set_linvel(velocity.linear, true);
    body.set_angvel(velocity.angular, true);
}

/// The velocity of a body, as the component has it.
pub(crate) fn velocity_of(body: &RigidBody) -> Velocity {
    Velocity::new(body.linvel(), body.angvel())
}

/// A builder of a body with the velocity of the component.
pub(crate) fn with_velocity(builder: RigidBodyBuilder, velocity: &Velocity) -> RigidBodyBuilder {
    builder.linvel(velocity.linear).angvel(velocity.angular)
}
