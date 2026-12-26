//! Physics systems.

// Systems of the ECS library take ownership of their parameters by design
#![allow(clippy::needless_pass_by_value)]

use vibe_core::ecs::{Active, Entity, Query, RemovedComponents, ResMut};

use glam::{Mat4, Quat, Vec3};

use crate::rapier::dynamics::RigidBody;
use vibe_core::components::{Parent, Transform};

use crate::changes::{velocity_of, Seen};
use crate::components::{ExternalForce, ExternalImpulse, RigidBodyType, Velocity};
use crate::order::by_entity;
use crate::place::{world_matrix, Place};
use crate::world::PhysicsWorld;

/// System to apply external forces and impulses.
pub fn apply_forces(
    mut world: ResMut<PhysicsWorld>,
    force_query: Query<(Entity, &ExternalForce), Active>,
    mut without_force: RemovedComponents<ExternalForce>,
    mut impulse_query: Query<(Entity, &mut ExternalImpulse), Active>,
) {
    // A body that lost its force stops being pushed.
    for entity in by_entity(without_force.read(), |entity| *entity) {
        if let Some(body) = world.body_mut(entity) {
            body.reset_forces(false);
            body.reset_torques(false);
        }
    }
    for (entity, force) in by_entity(force_query.iter(), |found| found.0) {
        if let Some(body) = world.body_mut(entity) {
            push(body, force);
        }
    }
    // An impulse acts once: it is applied, then set to zero.
    for (entity, mut impulse) in by_entity(impulse_query.iter_mut(), |found| found.0) {
        let (linear, angular) = (impulse.impulse, impulse.torque_impulse);
        if linear == Default::default() && angular == Default::default() {
            continue;
        }
        if let Some(body) = world.body_mut(entity) {
            body.apply_impulse(linear, true);
            body.apply_torque_impulse(angular, true);
        }
        *impulse = ExternalImpulse::default();
    }
}

/// Gives a body the force of its component for the next step.
fn push(body: &mut RigidBody, force: &ExternalForce) {
    // The library keeps a force until it is reset, so the force of the step before is taken
    // away first (REQ-PHYS-002).
    body.reset_forces(false);
    body.reset_torques(false);
    if force.force != Default::default() || force.torque != Default::default() {
        body.add_force(force.force, true);
        body.add_torque(force.torque, true);
    }
}

/// Writes the pose of each dynamic and kinematic body into the `Transform` of its entity.
///
/// The pose of a body is in the world. For an entity with a parent it is turned into the
/// pose under that parent, so that the world transform of the entity is where the body is
/// (REQ-PHYS-006). The scale of the entity is kept.
///
/// A `Transform` that has the pose already is not written, so a body at rest changes no
/// component.
pub fn sync_transforms_to_ecs(mut world: ResMut<PhysicsWorld>, mut query: Query<Moved>) {
    let poses: Vec<_> = world
        .entity_to_body
        .keys()
        .filter_map(|&entity| Some((entity, local_pose(entity, &world, &query)?)))
        .collect();
    for (entity, (position, rotation)) in poses {
        let Some((Some(mut transform), ..)) = query.get_mut(entity) else {
            continue;
        };
        let mut written = *transform;
        write_pose(&mut written, position, rotation);
        let seen = Seen::of(&written);
        if seen != Seen::of(&transform) {
            *transform = written;
        }
        // What the game changes from here on is seen as a change of its own.
        world.seen.insert(entity, seen);
    }
}

/// What the write-back reads of an entity, and the `Transform` it writes.
type Moved = (
    Option<&'static mut Transform>,
    Option<&'static Parent>,
    Option<&'static RigidBodyType>,
);

/// The pose that the `Transform` of an entity gets from its body. `None` for an entity
/// that the simulation does not move.
fn local_pose(entity: Entity, world: &PhysicsWorld, query: &Query<Moved>) -> Option<(Vec3, Quat)> {
    let (transform, parent, kind) = query.get(entity)?;
    transform?;
    let (position, rotation) = simulated_pose(entity, kind, world)?;
    let Some(parent) = parent else {
        return Some((position, rotation));
    };
    let above = world_matrix(parent.0, |entity| {
        let (transform, parent, kind) = query.get(entity)?;
        let local = transform.map(Transform::to_matrix);
        // An entity that the simulation moves is where its body is, whether its own
        // `Transform` was written in this step or not.
        if let Some((position, rotation)) = simulated_pose(entity, kind, world) {
            let scale = Place::of(plain_matrix(entity, query)).scale;
            let at_body = Mat4::from_scale_rotation_translation(scale, rotation, position);
            return Some((Some(at_body), None));
        }
        Some((local, parent.map(|parent| parent.0)))
    });
    #[cfg(dim3)]
    let scale = Place::of(plain_matrix(entity, query)).scale;
    #[cfg(dim3)]
    let world_pose = Mat4::from_scale_rotation_translation(scale, rotation, position);
    #[cfg(dim2)]
    let world_pose = Mat4::from_rotation_translation(rotation, position);
    let under = above.inverse() * world_pose;
    let (_, rotation, position) = under.to_scale_rotation_translation();
    Some((position, rotation))
}

/// The world matrix of an entity from the `Transform`s alone.
fn plain_matrix(entity: Entity, query: &Query<Moved>) -> Mat4 {
    world_matrix(entity, |entity| {
        let (transform, parent, _) = query.get(entity)?;
        Some((
            transform.map(Transform::to_matrix),
            parent.map(|parent| parent.0),
        ))
    })
}

/// The pose in the world of the body of an entity, when the simulation moves it.
fn simulated_pose(
    entity: Entity,
    kind: Option<&RigidBodyType>,
    world: &PhysicsWorld,
) -> Option<(Vec3, Quat)> {
    if matches!(kind, None | Some(RigidBodyType::Static)) {
        return None;
    }
    let handle = world.entity_to_body.get(&entity).copied()?;
    Some(pose_of(world.bodies.get(handle)?))
}

/// The position and the rotation of a body in the world.
pub(crate) fn pose_of(body: &RigidBody) -> (Vec3, Quat) {
    let pose = body.position();
    #[cfg(dim3)]
    let pose = (pose.translation, pose.rotation);
    #[cfg(dim2)]
    let pose = (
        pose.translation.extend(0.0),
        Quat::from_rotation_z(pose.rotation.angle()),
    );
    pose
}

#[cfg(dim3)]
fn write_pose(transform: &mut Transform, position: Vec3, rotation: Quat) {
    transform.position = position;
    // Decomposition puts any reflection on X. Restore the authored scale signs
    // without adding the compensating rotation to the entity a second time.
    let signs = Vec3::ONE.copysign(transform.scale);
    let (_, sign_turn, _) = Mat4::from_scale(signs).to_scale_rotation_translation();
    transform.rotation = rotation * sign_turn.inverse();
}

/// The simulation has two dimensions, so the depth of the entity is kept.
#[cfg(dim2)]
fn write_pose(transform: &mut Transform, position: Vec3, rotation: Quat) {
    transform.position.x = position.x;
    transform.position.y = position.y;
    transform.rotation = rotation;
}

/// Writes the velocity of each body into the `Velocity` of its entity.
///
/// A `Velocity` that has the value already is not written.
pub fn sync_velocities_from_rapier(
    mut world: ResMut<PhysicsWorld>,
    mut query: Query<(Entity, &mut Velocity)>,
) {
    for (entity, mut velocity) in &mut query {
        let handle = world.entity_to_body.get(&entity).copied();
        let Some(body) = handle.and_then(|handle| world.bodies.get(handle)) else {
            continue;
        };
        let now = velocity_of(body);
        if *velocity != now {
            *velocity = now.clone();
        }
        world.seen_velocities.insert(entity, now);
    }
}
