//! The bodies and colliders of the library follow the components of their entity
//! (REQ-PHYS-005, REQ-PHYS-011, REQ-PHYS-012).

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use crate::rapier::dynamics::{RigidBodyBuilder, RigidBodyType as LibraryBodyType};
use crate::rapier::geometry::{ColliderBuilder, SharedShape};
use crate::rapier::math::Pose;
use crate::rapier::pipeline::ActiveEvents;
use vibe_core::ecs::{Active, Changed, Entity, Query, RemovedComponents, ResMut};

use crate::changes::{with_velocity, Seen};
#[cfg(dim3)]
use crate::components::ModelShapeState;
use crate::components::{Collider, CollisionGroups, RigidBodyType, Velocity};
use crate::modifiers::{apply_all, interaction_groups, Modifiers};
use crate::order::by_entity;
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
    for entity in by_entity(removed_bodies.read(), |entity| *entity) {
        world.suspended.remove(&entity);
        if world.remove_body(entity) {
            log::debug!("Removed rigid body for entity {entity:?}");
        }
    }
    for entity in by_entity(removed_colliders.read(), |entity| *entity) {
        #[cfg(dim3)]
        world.cooked.remove(&entity);
        if world.remove_collider(entity) {
            log::debug!("Removed collider for entity {entity:?}");
        }
        hold_body(&mut world, entity, false);
    }
}

/// Creates a body for each entity that gained `RigidBodyType`, at the place of the entity
/// in the world and with its `Velocity`. A collider that the entity has already is
/// attached to the body.
///
/// A `RigidBodyType` that changed changes the kind of the body that exists.
pub fn sync_new_bodies(
    mut world: ResMut<PhysicsWorld>,
    query: Query<
        (
            Entity,
            &RigidBodyType,
            Option<&Velocity>,
            Modifiers<'static>,
            Option<&Collider>,
            Option<&CollisionGroups>,
        ),
        (Active, Changed<RigidBodyType>),
    >,
    nodes: Nodes,
) {
    for (entity, kind, velocity, modifiers, collider, groups) in
        by_entity(query.iter(), |found| found.0)
    {
        let place = place_of(entity, &nodes);
        let attaching =
            world.body_handle(entity).is_none() && world.collider_handle(entity).is_some();
        sync_body(
            &mut world,
            entity,
            kind,
            velocity,
            modifiers,
            collider,
            || place,
        );
        #[cfg(dim3)]
        if let (true, Some(collider)) = (attaching, collider) {
            bring_collider_in_line(&mut world, entity, (collider, groups), &place);
        }
        #[cfg(dim2)]
        let _ = (attaching, groups);
        see(&mut world, entity, &nodes);
    }
}

/// Creates a body from the current components, or updates its kind in place.
/// A returning body uses the same creation path as a newly spawned one.
pub(crate) fn sync_body(
    world: &mut PhysicsWorld,
    entity: Entity,
    kind: &RigidBodyType,
    velocity: Option<&Velocity>,
    modifiers: Modifiers<'_>,
    collider: Option<&Collider>,
    place: impl FnOnce() -> Place,
) {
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
        return;
    }
    let place = place();
    let mut builder = RigidBodyBuilder::new(kind).pose(pose(&place));
    if let Some(velocity) = velocity {
        builder = with_velocity(builder, velocity);
        world.seen_velocities.insert(entity, velocity.clone());
    }
    let mut body = builder.build();
    apply_all(&mut body, modifiers);
    if collider.and_then(model_shape_not_cooked) == Some(true) {
        body.set_enabled(false);
    }
    let relative = collider.map_or(Pose::IDENTITY, |c| relative_pose(c, &place));
    world.add_body(entity, body, relative);
    log::debug!("Created rigid body for entity {entity:?}");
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
    query: Query<(Entity, &Collider, Option<&CollisionGroups>), (Active, Changed<Collider>)>,
    nodes: Nodes,
) {
    for (entity, collider, groups) in by_entity(query.iter(), |found| found.0) {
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
    if let Some(waits) = model_shape_not_cooked(collider) {
        world.remove_collider(entity);
        hold_body(world, entity, waits);
        return;
    }
    let Some(shape) = built(world, entity, collider, place) else {
        log::warn!(
            "the shape {} of the collider of the entity {entity:?} cannot be built; \
             the entity has no collider",
            shape::name(&collider.shape)
        );
        world.remove_collider(entity);
        return;
    };
    let relative = relative_pose(collider, place);
    #[cfg(dim3)]
    let refresh_pose = relative != Pose::IDENTITY
        || world
            .collider_handle(entity)
            .and_then(|h| world.colliders.get(h))
            .is_some_and(|previous| {
                previous.position_wrt_parent().map_or_else(
                    || *previous.position() != pose(place),
                    |previous| *previous != Pose::IDENTITY,
                )
            });
    let absolute = world
        .body_handle(entity)
        .and_then(|h| world.bodies.get(h))
        .map_or(pose(place), |body| *body.position())
        * relative;
    if !update(world, entity, collider, shape.clone(), relative, absolute) {
        let at = if world.body_handle(entity).is_some() {
            relative
        } else {
            absolute
        };
        create(world, entity, (collider, groups), shape, at);
        log::debug!("Created collider for entity {entity:?}");
    }
    #[cfg(dim3)]
    if let (true, Some(handle)) = (refresh_pose, world.collider_handle(entity)) {
        world.refresh_query_collider(handle);
    }
    crate::impacts::follow(world, entity, collider);
    hold_body(world, entity, false);
}

/// The shape of the library for a collider at its place. Triangles made in code are cooked
/// once for an entity and kept (`shape::build_for`).
#[cfg(dim3)]
fn built(
    world: &mut PhysicsWorld,
    entity: Entity,
    collider: &Collider,
    place: &Place,
) -> Option<SharedShape> {
    let mut kept = world.cooked.remove(&entity);
    let shape = shape::build_for(&mut kept, &collider.shape, place.scale);
    if let Some(kept) = kept {
        world.cooked.insert(entity, kept);
    }
    shape
}

#[cfg(dim2)]
fn built(
    _: &mut PhysicsWorld,
    _: Entity,
    collider: &Collider,
    place: &Place,
) -> Option<SharedShape> {
    shape::build(&collider.shape, place.scale)
}

/// For a shape made from a model that is not cooked: whether it waits (`true`) or failed
/// (`false`). `None` for any other collider (REQ-PHYS-027).
#[cfg(dim3)]
fn model_shape_not_cooked(collider: &Collider) -> Option<bool> {
    match collider.shape.model_state()? {
        ModelShapeState::Waiting => Some(true),
        ModelShapeState::Failed => Some(false),
        ModelShapeState::Cooked(_) => None,
    }
}

#[cfg(dim2)]
fn model_shape_not_cooked(_: &Collider) -> Option<bool> {
    None
}

/// Keeps the body of an entity still while its collider waits for a model, and lets it go
/// when the wait is over. A body is not disabled for any other reason.
fn hold_body(world: &mut PhysicsWorld, entity: Entity, hold: bool) {
    if let Some(body) = world.body_mut(entity) {
        if body.is_enabled() == hold {
            body.set_enabled(!hold);
        }
    }
}

/// Writes the component into the collider that the entity has. `false` when it has none.
fn update(
    world: &mut PhysicsWorld,
    entity: Entity,
    from: &Collider,
    shape: SharedShape,
    relative: Pose,
    absolute: Pose,
) -> bool {
    let handle = world.entity_to_collider.get(&entity).copied();
    let Some(collider) = handle.and_then(|handle| world.colliders.get_mut(handle)) else {
        return false;
    };
    collider.set_shape(shape);
    #[cfg(dim3)]
    {
        if collider.parent().is_some() {
            collider.set_position_wrt_parent(relative);
        }
        collider.set_position(absolute);
    }
    #[cfg(dim2)]
    let _ = (relative, absolute);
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
    pose: Pose,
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
#[cfg(dim3)]
pub(crate) fn pose(place: &Place) -> Pose {
    // The library wants a rotation of length one.
    Pose::from_parts(place.position, place.rotation.normalize())
}

/// Position and rotation of a place, as the library wants them.
#[cfg(dim2)]
pub(crate) fn pose(place: &Place) -> Pose {
    let angle = place.rotation.to_euler(glam::EulerRot::ZYX).0;
    Pose::new(place.position.truncate(), angle)
}

/// The collider's pose relative to its entity, after signed displacement scaling.
#[cfg(dim3)]
pub(crate) fn relative_pose(collider: &Collider, place: &Place) -> Pose {
    Pose::from_parts(
        place.scale * collider.local_position,
        collider.local_rotation(),
    )
}

#[cfg(dim2)]
pub(crate) fn relative_pose(_: &Collider, _: &Place) -> Pose {
    Pose::IDENTITY
}
