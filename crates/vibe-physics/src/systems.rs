//! Physics systems.

// Bevy ECS system functions take ownership of their parameters by design
#![allow(clippy::needless_pass_by_value)]

use vibe_core::ecs::{Entity, Query, RemovedComponents, ResMut};

#[cfg(all(feature = "2d", not(feature = "3d")))]
use glam::Vec2;
use glam::{Mat4, Quat, Vec3};

use vibe_core::components::{Parent, Transform};

use crate::changes::{velocity_of, Seen};
use crate::components::{ExternalForce, ExternalImpulse, RigidBodyType, Velocity};
use crate::place::{world_matrix, Place};
use crate::world::PhysicsWorld;

/// System to apply external forces and impulses.
pub fn apply_forces(
    mut world: ResMut<PhysicsWorld>,
    force_query: Query<(Entity, &ExternalForce)>,
    mut without_force: RemovedComponents<ExternalForce>,
    mut impulse_query: Query<(Entity, &mut ExternalImpulse)>,
) {
    // A body that lost its force stops being pushed.
    for entity in without_force.read() {
        let handle = world.entity_to_body.get(&entity).copied();
        if let Some(body) = handle.and_then(|handle| world.bodies.get_mut(handle)) {
            body.reset_forces(false);
            body.reset_torques(false);
        }
    }

    // Collect force data first to avoid borrow conflicts
    let forces: Vec<_> = force_query
        .iter()
        .map(|(e, f)| {
            (
                e,
                #[cfg(all(feature = "2d", not(feature = "3d")))]
                (f.force, f.torque),
                #[cfg(feature = "3d")]
                (f.force, f.torque),
            )
        })
        .collect();

    // Apply persistent forces
    for (entity, force_data) in forces {
        if let Some(handle) = world.entity_to_body.get(&entity).copied() {
            if let Some(body) = world.bodies.get_mut(handle) {
                #[cfg(all(feature = "2d", not(feature = "3d")))]
                {
                    use rapier2d::prelude::*;
                    let (force, torque) = force_data;
                    // The library keeps a force until it is reset, so the force of the step
                    // before is taken away first (REQ-PHYS-002).
                    body.reset_forces(false);
                    body.reset_torques(false);
                    if force != Vec2::ZERO || torque != 0.0 {
                        body.add_force(vector![force.x, force.y], true);
                        body.add_torque(torque, true);
                    }
                }
                #[cfg(feature = "3d")]
                {
                    use rapier3d::prelude::*;
                    let (force, torque) = force_data;
                    // The library keeps a force until it is reset, so the force of the step
                    // before is taken away first (REQ-PHYS-002).
                    body.reset_forces(false);
                    body.reset_torques(false);
                    if force != Vec3::ZERO || torque != Vec3::ZERO {
                        body.add_force(vector![force.x, force.y, force.z], true);
                        body.add_torque(vector![torque.x, torque.y, torque.z], true);
                    }
                }
            }
        }
    }

    // Collect impulse data
    let impulses: Vec<_> = impulse_query
        .iter()
        .map(|(e, i)| {
            (
                e,
                #[cfg(all(feature = "2d", not(feature = "3d")))]
                (i.impulse, i.torque_impulse),
                #[cfg(feature = "3d")]
                (i.impulse, i.torque_impulse),
            )
        })
        .collect();

    // Apply one-shot impulses
    for (entity, impulse_data) in &impulses {
        #[cfg(all(feature = "2d", not(feature = "3d")))]
        let has_impulse = impulse_data.0 != Vec2::ZERO || impulse_data.1 != 0.0;
        #[cfg(feature = "3d")]
        let has_impulse = impulse_data.0 != Vec3::ZERO || impulse_data.1 != Vec3::ZERO;

        if !has_impulse {
            continue;
        }

        if let Some(handle) = world.entity_to_body.get(entity).copied() {
            if let Some(body) = world.bodies.get_mut(handle) {
                #[cfg(all(feature = "2d", not(feature = "3d")))]
                {
                    use rapier2d::prelude::*;
                    let (impulse, torque_impulse) = *impulse_data;
                    body.apply_impulse(vector![impulse.x, impulse.y], true);
                    body.apply_torque_impulse(torque_impulse, true);
                }
                #[cfg(feature = "3d")]
                {
                    use rapier3d::prelude::*;
                    let (impulse, torque_impulse) = *impulse_data;
                    body.apply_impulse(vector![impulse.x, impulse.y, impulse.z], true);
                    body.apply_torque_impulse(
                        vector![torque_impulse.x, torque_impulse.y, torque_impulse.z],
                        true,
                    );
                }
            }
        }
    }

    // Clear impulses after application
    for (entity, mut impulse) in &mut impulse_query {
        // Check if this entity was in our impulses list
        if impulses.iter().any(|(e, _)| *e == entity) {
            #[cfg(all(feature = "2d", not(feature = "3d")))]
            {
                impulse.impulse = Vec2::ZERO;
                impulse.torque_impulse = 0.0;
            }
            #[cfg(feature = "3d")]
            {
                impulse.impulse = Vec3::ZERO;
                impulse.torque_impulse = Vec3::ZERO;
            }
        }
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
    let under = above.inverse() * Mat4::from_rotation_translation(rotation, position);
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
    let body = world.bodies.get(handle)?;
    #[cfg(feature = "3d")]
    let pose = crate::convert::convert3d::from_isometry(body.position());
    #[cfg(all(feature = "2d", not(feature = "3d")))]
    let pose = {
        let (position, angle) = crate::convert::convert2d::from_isometry(body.position());
        (position.extend(0.0), Quat::from_rotation_z(angle))
    };
    Some(pose)
}

#[cfg(feature = "3d")]
fn write_pose(transform: &mut Transform, position: Vec3, rotation: Quat) {
    transform.position = position;
    transform.rotation = rotation;
}

/// The simulation has two dimensions, so the depth of the entity is kept.
#[cfg(all(feature = "2d", not(feature = "3d")))]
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
