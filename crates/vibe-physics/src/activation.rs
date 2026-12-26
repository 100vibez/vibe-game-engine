//! REQ-CORE-028: apply the frame boundary to both dimensions before the first
//! spatial query, even when the frame has no fixed step.

use vibe_core::components::{Parent, Transform};
use vibe_core::ecs::{Entity, World};
use vibe_core::StepPoses;

use crate::changes::{velocity_of, Seen};
use crate::components::{Collider, RigidBodyType, Velocity};
use crate::place::{world_matrix, Place};
use crate::sync::{bring_collider_in_line, sync_body};
use crate::world::PhysicsWorld;

pub(crate) fn sync_activation(world: &mut World) {
    if world.activation_changes().is_empty() {
        return;
    }
    world.resource_scope::<PhysicsWorld, _>(|world, mut physics| {
        world.resource_scope::<StepPoses, _>(|world, mut poses| {
            sync_changes(world, &mut physics, &mut poses);
        });
    });
}

fn sync_changes(world: &World, physics: &mut PhysicsWorld, poses: &mut StepPoses) {
    // In the order of the entities, not of the calls of the game: an entity that is turned
    // on gets a new body, and the order of the new bodies decides a step (`order`).
    let changes = crate::order::by_entity(world.activation_changes().iter().copied(), |e| *e);
    for entity in changes {
        if world.is_active(entity) {
            restore(world, physics, entity);
        } else if physics.knows(entity) {
            poses.forget(entity);
            suspend(physics, entity);
        }
    }
}

fn suspend(physics: &mut PhysicsWorld, entity: Entity) {
    if let Some(handle) = physics.body_handle(entity) {
        let saved = velocity_of(&physics.bodies[handle]);
        physics.suspended.insert(entity, saved);
    }
    // Forget the handle mappings too. The pipeline can still report a separation
    // for the discarded pair, but it no longer has two live participants.
    physics.remove_collider(entity);
    physics.remove_body(entity);
}

fn restore(world: &World, physics: &mut PhysicsWorld, entity: Entity) {
    let saved = physics.suspended.remove(&entity);
    let kind = world.get::<RigidBodyType>(entity);
    let collider = world.get::<Collider>(entity);
    if kind.is_none() && collider.is_none() {
        return;
    }
    let place = Place::of(world_matrix(entity, |node| {
        let local = world.get::<Transform>(node).map(Transform::to_matrix);
        let parent = world.get::<Parent>(node).map(|p| p.0);
        Some((local, parent))
    }));
    if let Some(kind) = kind {
        let velocity = world.get::<Velocity>(entity).or(saved.as_ref());
        let modifiers = (
            world.get(entity),
            world.get(entity),
            world.get(entity),
            world.get(entity),
        );
        sync_body(physics, entity, kind, velocity, modifiers, collider, || {
            place
        });
    }
    if let Some(collider) = collider {
        let groups = world.get(entity);
        bring_collider_in_line(physics, entity, (collider, groups), &place);
        if let Some(handle) = physics.collider_handle(entity) {
            physics.refresh_query_collider(handle);
        }
    }
    if let Some(transform) = world.get::<Transform>(entity) {
        physics.seen.insert(entity, Seen::of(transform));
    }
}

#[cfg(test)]
mod tests;
