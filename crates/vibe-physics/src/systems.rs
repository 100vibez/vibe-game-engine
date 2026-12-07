//! Physics systems.

// Bevy ECS system functions take ownership of their parameters by design
#![allow(clippy::needless_pass_by_value)]

use vibe_core::ecs::{Added, Entity, Query, RemovedComponents, Res, ResMut};

#[cfg(all(feature = "2d", not(feature = "3d")))]
use glam::Vec2;
#[cfg(feature = "3d")]
use glam::Vec3;

use vibe_core::components::Transform;

use crate::components::{Collider, ExternalForce, ExternalImpulse, RigidBodyType, Velocity};
use crate::config::PhysicsConfig;
use crate::world::PhysicsWorld;

#[cfg(feature = "3d")]
use crate::convert::convert3d::na_to_quat;

/// System to spawn rigid bodies in Rapier for new entities.
pub fn sync_new_bodies(
    mut world: ResMut<PhysicsWorld>,
    query: Query<(Entity, &RigidBodyType, &Transform), Added<RigidBodyType>>,
) {
    for (entity, rigid_body_type, transform) in query.iter() {
        // Skip if already registered
        if world.entity_to_body.contains_key(&entity) {
            continue;
        }

        #[cfg(all(feature = "2d", not(feature = "3d")))]
        {
            use rapier2d::prelude::*;

            let body_type = match rigid_body_type {
                crate::components::RigidBodyType::Dynamic => {
                    rapier2d::dynamics::RigidBodyType::Dynamic
                }
                crate::components::RigidBodyType::Static => {
                    rapier2d::dynamics::RigidBodyType::Fixed
                }
                crate::components::RigidBodyType::KinematicPositionBased => {
                    rapier2d::dynamics::RigidBodyType::KinematicPositionBased
                }
                crate::components::RigidBodyType::KinematicVelocityBased => {
                    rapier2d::dynamics::RigidBodyType::KinematicVelocityBased
                }
            };

            let rb = RigidBodyBuilder::new(body_type)
                .translation(vector![transform.position.x, transform.position.y])
                .rotation(transform.rotation.to_euler(glam::EulerRot::ZYX).0)
                .build();

            let handle = world.bodies.insert(rb);
            world.entity_to_body.insert(entity, handle);
            world.body_to_entity.insert(handle, entity);
        }

        #[cfg(feature = "3d")]
        {
            use rapier3d::prelude::*;

            let body_type = match rigid_body_type {
                crate::components::RigidBodyType::Dynamic => {
                    rapier3d::dynamics::RigidBodyType::Dynamic
                }
                crate::components::RigidBodyType::Static => {
                    rapier3d::dynamics::RigidBodyType::Fixed
                }
                crate::components::RigidBodyType::KinematicPositionBased => {
                    rapier3d::dynamics::RigidBodyType::KinematicPositionBased
                }
                crate::components::RigidBodyType::KinematicVelocityBased => {
                    rapier3d::dynamics::RigidBodyType::KinematicVelocityBased
                }
            };

            // Convert quaternion to axis-angle representation
            let (axis, angle) = transform.rotation.to_axis_angle();
            let axis_angle = vector![axis.x * angle, axis.y * angle, axis.z * angle];

            let rb = RigidBodyBuilder::new(body_type)
                .translation(vector![
                    transform.position.x,
                    transform.position.y,
                    transform.position.z
                ])
                .rotation(axis_angle)
                .build();

            let handle = world.bodies.insert(rb);
            world.entity_to_body.insert(entity, handle);
            world.body_to_entity.insert(handle, entity);
        }

        log::debug!("Created rigid body for entity {entity:?}");
    }
}

/// System to spawn colliders in Rapier for new entities.
pub fn sync_new_colliders(
    mut world: ResMut<PhysicsWorld>,
    query: Query<(Entity, &Collider), Added<Collider>>,
) {
    for (entity, collider) in query.iter() {
        // Skip if already registered
        if world.entity_to_collider.contains_key(&entity) {
            continue;
        }

        // Get the body handle if it exists
        let body_handle = world.entity_to_body.get(&entity).copied();

        #[cfg(all(feature = "2d", not(feature = "3d")))]
        {
            use crate::components::ColliderShape;
            use rapier2d::prelude::*;

            let shape: SharedShape = match &collider.shape {
                ColliderShape::Box { half_extents } => {
                    SharedShape::cuboid(half_extents.x, half_extents.y)
                }
                ColliderShape::Circle { radius } => SharedShape::ball(*radius),
                ColliderShape::Capsule {
                    half_height,
                    radius,
                } => SharedShape::capsule_y(*half_height, *radius),
                ColliderShape::ConvexPolygon { points } => {
                    let pts: Vec<_> = points.iter().map(|p| point![p.x, p.y]).collect();
                    SharedShape::convex_hull(&pts).unwrap_or_else(|| SharedShape::ball(0.5))
                }
                ColliderShape::Segment { a, b } => {
                    SharedShape::segment(point![a.x, a.y], point![b.x, b.y])
                }
                ColliderShape::Triangle { a, b, c } => {
                    SharedShape::triangle(point![a.x, a.y], point![b.x, b.y], point![c.x, c.y])
                }
            };

            let col = ColliderBuilder::new(shape)
                .friction(collider.friction)
                .restitution(collider.restitution)
                .density(collider.density)
                .sensor(collider.sensor)
                .build();

            // Use destructuring to get separate mutable borrows
            let PhysicsWorld {
                colliders: collider_set,
                bodies: body_set,
                entity_to_collider,
                collider_to_entity,
                ..
            } = &mut *world;

            let handle = if let Some(body_handle) = body_handle {
                collider_set.insert_with_parent(col, body_handle, body_set)
            } else {
                collider_set.insert(col)
            };

            entity_to_collider.insert(entity, handle);
            collider_to_entity.insert(handle, entity);
        }

        #[cfg(feature = "3d")]
        {
            use crate::components::ColliderShape;
            use rapier3d::prelude::*;

            let shape: SharedShape = match &collider.shape {
                ColliderShape::Box { half_extents } => {
                    SharedShape::cuboid(half_extents.x, half_extents.y, half_extents.z)
                }
                ColliderShape::Sphere { radius } => SharedShape::ball(*radius),
                ColliderShape::Capsule {
                    half_height,
                    radius,
                } => SharedShape::capsule_y(*half_height, *radius),
                ColliderShape::Cylinder {
                    half_height,
                    radius,
                } => SharedShape::cylinder(*half_height, *radius),
                ColliderShape::Cone {
                    half_height,
                    radius,
                } => SharedShape::cone(*half_height, *radius),
                ColliderShape::ConvexHull { points } => {
                    let pts: Vec<_> = points.iter().map(|p| point![p.x, p.y, p.z]).collect();
                    SharedShape::convex_hull(&pts).unwrap_or_else(|| SharedShape::ball(0.5))
                }
                ColliderShape::TriMesh { vertices, indices } => {
                    let verts: Vec<_> = vertices.iter().map(|v| point![v.x, v.y, v.z]).collect();
                    SharedShape::trimesh(verts, indices.clone())
                        .unwrap_or_else(|_| SharedShape::ball(0.5))
                }
            };

            let col = ColliderBuilder::new(shape)
                .friction(collider.friction)
                .restitution(collider.restitution)
                .density(collider.density)
                .sensor(collider.sensor)
                .build();

            // Use destructuring to get separate mutable borrows
            let PhysicsWorld {
                colliders: collider_set,
                bodies: body_set,
                entity_to_collider,
                collider_to_entity,
                ..
            } = &mut *world;

            let handle = if let Some(body_handle) = body_handle {
                collider_set.insert_with_parent(col, body_handle, body_set)
            } else {
                collider_set.insert(col)
            };

            entity_to_collider.insert(entity, handle);
            collider_to_entity.insert(handle, entity);
        }

        log::debug!("Created collider for entity {entity:?}");
    }
}

/// System to remove physics objects when entities are despawned.
pub fn sync_removed_bodies(
    mut world: ResMut<PhysicsWorld>,
    mut removed_bodies: RemovedComponents<RigidBodyType>,
    mut removed_colliders: RemovedComponents<Collider>,
) {
    // Collect entities to remove first
    let bodies_to_remove: Vec<Entity> = removed_bodies.read().collect();
    let colliders_to_remove: Vec<Entity> = removed_colliders.read().collect();

    // Remove bodies
    for entity in bodies_to_remove {
        if let Some(handle) = world.entity_to_body.remove(&entity) {
            // Get mutable references to all needed components
            let PhysicsWorld {
                bodies,
                island_manager,
                colliders,
                impulse_joints,
                multibody_joints,
                ..
            } = &mut *world;

            bodies.remove(
                handle,
                island_manager,
                colliders,
                impulse_joints,
                multibody_joints,
                true,
            );
            world.body_to_entity.remove(&handle);
            log::debug!("Removed rigid body for entity {entity:?}");
        }
    }

    // Remove orphan colliders
    for entity in colliders_to_remove {
        if let Some(handle) = world.entity_to_collider.remove(&entity) {
            let PhysicsWorld {
                colliders,
                island_manager,
                bodies,
                ..
            } = &mut *world;

            colliders.remove(handle, island_manager, bodies, true);
            world.collider_to_entity.remove(&handle);
            log::debug!("Removed collider for entity {entity:?}");
        }
    }
}

/// System to apply external forces and impulses.
pub fn apply_forces(
    mut world: ResMut<PhysicsWorld>,
    force_query: Query<(Entity, &ExternalForce)>,
    mut impulse_query: Query<(Entity, &mut ExternalImpulse)>,
) {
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
                    body.add_force(vector![force.x, force.y], true);
                    body.add_torque(torque, true);
                }
                #[cfg(feature = "3d")]
                {
                    use rapier3d::prelude::*;
                    let (force, torque) = force_data;
                    body.add_force(vector![force.x, force.y, force.z], true);
                    body.add_torque(vector![torque.x, torque.y, torque.z], true);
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

/// System to step the physics simulation.
pub fn physics_step(config: Res<PhysicsConfig>, mut world: ResMut<PhysicsWorld>) {
    if config.paused {
        return;
    }

    // Update integration parameters
    world.integration_parameters.dt = config.dt();
    world.integration_parameters.num_solver_iterations = config.solver_iterations as usize;

    #[cfg(all(feature = "2d", not(feature = "3d")))]
    {
        use rapier2d::prelude::*;

        let gravity = vector![config.gravity.x, config.gravity.y];

        let PhysicsWorld {
            physics_pipeline,
            integration_parameters,
            island_manager,
            broad_phase,
            narrow_phase,
            bodies,
            colliders,
            impulse_joints,
            multibody_joints,
            ccd_solver,
            ..
        } = &mut *world;

        physics_pipeline.step(
            &gravity,
            integration_parameters,
            island_manager,
            broad_phase,
            narrow_phase,
            bodies,
            colliders,
            impulse_joints,
            multibody_joints,
            ccd_solver,
            &(),
            &(),
        );
    }

    #[cfg(feature = "3d")]
    {
        use rapier3d::prelude::*;

        let gravity = vector![config.gravity.x, config.gravity.y, config.gravity.z];

        let PhysicsWorld {
            physics_pipeline,
            integration_parameters,
            island_manager,
            broad_phase,
            narrow_phase,
            bodies,
            colliders,
            impulse_joints,
            multibody_joints,
            ccd_solver,
            ..
        } = &mut *world;

        physics_pipeline.step(
            &gravity,
            integration_parameters,
            island_manager,
            broad_phase,
            narrow_phase,
            bodies,
            colliders,
            impulse_joints,
            multibody_joints,
            ccd_solver,
            &(),
            &(),
        );
    }
}

/// System to sync transforms from Rapier back to ECS.
pub fn sync_transforms_to_ecs(
    world: Res<PhysicsWorld>,
    mut query: Query<(Entity, &mut Transform, &RigidBodyType)>,
) {
    for (entity, mut transform, rigid_body_type) in &mut query {
        // Only sync dynamic and kinematic bodies
        if *rigid_body_type == RigidBodyType::Static {
            continue;
        }

        if let Some(handle) = world.entity_to_body.get(&entity).copied() {
            if let Some(body) = world.bodies.get(handle) {
                let pos = body.translation();
                let rot = body.rotation();

                #[cfg(all(feature = "2d", not(feature = "3d")))]
                {
                    transform.position.x = pos.x;
                    transform.position.y = pos.y;
                    transform.rotation = glam::Quat::from_rotation_z(rot.angle());
                }

                #[cfg(feature = "3d")]
                {
                    transform.position.x = pos.x;
                    transform.position.y = pos.y;
                    transform.position.z = pos.z;
                    transform.rotation = na_to_quat(rot);
                }
            }
        }
    }
}

/// System to sync velocity components from Rapier.
pub fn sync_velocities_from_rapier(
    world: Res<PhysicsWorld>,
    mut query: Query<(Entity, &mut Velocity)>,
) {
    for (entity, mut velocity) in &mut query {
        if let Some(handle) = world.entity_to_body.get(&entity).copied() {
            if let Some(body) = world.bodies.get(handle) {
                let linvel = body.linvel();
                let angvel = body.angvel();

                #[cfg(all(feature = "2d", not(feature = "3d")))]
                {
                    velocity.linear = Vec2::new(linvel.x, linvel.y);
                    velocity.angular = angvel;
                }

                #[cfg(feature = "3d")]
                {
                    velocity.linear = Vec3::new(linvel.x, linvel.y, linvel.z);
                    velocity.angular = Vec3::new(angvel.x, angvel.y, angvel.z);
                }
            }
        }
    }
}
