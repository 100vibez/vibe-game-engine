//! The bodies and colliders of the library follow the components of their entity
//! (REQ-PHYS-005, REQ-PHYS-011, REQ-PHYS-012).

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

#[cfg(all(feature = "2d", not(feature = "3d")))]
use rapier2d as rapier;
#[cfg(feature = "3d")]
use rapier3d as rapier;

use rapier::dynamics::{RigidBodyBuilder, RigidBodyType as LibraryBodyType};
use rapier::geometry::{ColliderBuilder, SharedShape};
use rapier::math::{Isometry, Real};
use rapier::pipeline::ActiveEvents;
use vibe_core::ecs::{Changed, Entity, Query, RemovedComponents, ResMut};

use crate::changes::{with_velocity, Seen};
use crate::components::{Collider, CollisionGroups, RigidBodyType, Velocity};
use crate::modifiers::{apply_all, interaction_groups, Modifiers};
use crate::place::{place_of, Nodes, Place};
use crate::shape;
use crate::world::PhysicsWorld;

/// Removes the body of an entity that lost `RigidBodyType`, and the collider of an entity
/// that lost `Collider`. A despawned entity lost both.
///
/// A collider whose body is removed stays, without a body, where it was.
pub fn sync_removed_bodies(
    mut world: ResMut<PhysicsWorld>,
    mut removed_bodies: RemovedComponents<RigidBodyType>,
    mut removed_colliders: RemovedComponents<Collider>,
) {
    for entity in removed_bodies.read() {
        if world.remove_body(entity) {
            log::debug!("Removed rigid body for entity {entity:?}");
        }
    }
    for entity in removed_colliders.read() {
        if world.remove_collider(entity) {
            log::debug!("Removed collider for entity {entity:?}");
        }
    }
}

/// Creates a body for each entity that gained `RigidBodyType`, at the place of the entity
/// in the world and with its `Velocity`. A collider that the entity has already is
/// attached to the body.
///
/// A `RigidBodyType` that changed changes the kind of the body that exists.
pub fn sync_new_bodies(
    mut world: ResMut<PhysicsWorld>,
    query: Query<(Entity, &RigidBodyType, Option<&Velocity>, Modifiers), Changed<RigidBodyType>>,
    nodes: Nodes,
) {
    for (entity, kind, velocity, modifiers) in query.iter() {
        let kind = match kind {
            RigidBodyType::Dynamic => LibraryBodyType::Dynamic,
            RigidBodyType::Static => LibraryBodyType::Fixed,
            RigidBodyType::KinematicPositionBased => LibraryBodyType::KinematicPositionBased,
            RigidBodyType::KinematicVelocityBased => LibraryBodyType::KinematicVelocityBased,
        };
        let handle = world.entity_to_body.get(&entity).copied();
        if let Some(body) = handle.and_then(|handle| world.bodies.get_mut(handle)) {
            if body.body_type() != kind {
                body.set_body_type(kind, true);
            }
            continue;
        }
        let pose = pose(&place_of(entity, &nodes));
        let mut builder = RigidBodyBuilder::new(kind).pose(pose);
        if let Some(velocity) = velocity {
            builder = with_velocity(builder, velocity);
            world.seen_velocities.insert(entity, velocity.clone());
        }
        let mut body = builder.build();
        apply_all(&mut body, modifiers);
        world.add_body(entity, body);
        see(&mut world, entity, &nodes);
        log::debug!("Created rigid body for entity {entity:?}");
    }
}

/// Keeps the `Transform` that a new body or collider was made from, unless physics has
/// one of the entity already: a change since then is still to be applied.
fn see(world: &mut PhysicsWorld, entity: Entity, nodes: &Nodes) {
    if let Some((Some(transform), _)) = nodes.get(entity) {
        world.seen.entry(entity).or_insert(Seen::of(transform));
    }
}

/// Creates a collider for each entity that gained `Collider`, and brings the collider of
/// an entity whose `Collider` changed in line with the component.
///
/// The shape has the scale of the entity in the world. The collider is attached to the
/// body of the entity. Without a body it is at the place of the entity in the world. A
/// shape that cannot be built leaves the entity without a collider, with a warning.
pub fn sync_new_colliders(
    mut world: ResMut<PhysicsWorld>,
    query: Query<(Entity, &Collider, Option<&CollisionGroups>), Changed<Collider>>,
    nodes: Nodes,
) {
    for (entity, collider, groups) in query.iter() {
        let place = place_of(entity, &nodes);
        bring_collider_in_line(&mut world, entity, (collider, groups), &place);
        if world.entity_to_collider.contains_key(&entity) {
            see(&mut world, entity, &nodes);
        }
    }
}

/// Gives an entity the collider that its component and its place ask for: a new one, the
/// one it has with new values, or none when the shape cannot be built.
pub(crate) fn bring_collider_in_line(
    world: &mut PhysicsWorld,
    entity: Entity,
    (collider, groups): (&Collider, Option<&CollisionGroups>),
    place: &Place,
) {
    let Some(shape) = shape::build(&collider.shape, place.scale) else {
        log::warn!(
            "the shape {} of the collider of the entity {entity:?} cannot be built; \
             the entity has no collider",
            shape::name(&collider.shape)
        );
        world.remove_collider(entity);
        return;
    };
    if !update(world, entity, collider, shape.clone()) {
        create(world, entity, (collider, groups), shape, pose(place));
        log::debug!("Created collider for entity {entity:?}");
    }
}

/// Writes the component into the collider that the entity has. `false` when it has none.
fn update(world: &mut PhysicsWorld, entity: Entity, from: &Collider, shape: SharedShape) -> bool {
    let handle = world.entity_to_collider.get(&entity).copied();
    let Some(collider) = handle.and_then(|handle| world.colliders.get_mut(handle)) else {
        return false;
    };
    collider.set_shape(shape);
    collider.set_friction(from.friction);
    collider.set_restitution(from.restitution);
    collider.set_density(from.density);
    collider.set_sensor(from.sensor);
    true
}

fn create(
    world: &mut PhysicsWorld,
    entity: Entity,
    (from, groups): (&Collider, Option<&CollisionGroups>),
    shape: SharedShape,
    pose: Isometry<Real>,
) {
    let collider = ColliderBuilder::new(shape)
        .friction(from.friction)
        .restitution(from.restitution)
        .density(from.density)
        .sensor(from.sensor)
        .active_events(ActiveEvents::COLLISION_EVENTS)
        .collision_groups(interaction_groups(groups))
        .position(pose)
        .build();
    world.add_collider(entity, collider);
}

/// Position and rotation of a place, as the library wants them.
#[cfg(feature = "3d")]
pub(crate) fn pose(place: &Place) -> Isometry<Real> {
    crate::convert::convert3d::to_isometry(place.position, place.rotation)
}

/// Position and rotation of a place, as the library wants them.
#[cfg(all(feature = "2d", not(feature = "3d")))]
pub(crate) fn pose(place: &Place) -> Isometry<Real> {
    let angle = place.rotation.to_euler(glam::EulerRot::ZYX).0;
    crate::convert::convert2d::to_isometry(place.position.truncate(), angle)
}
