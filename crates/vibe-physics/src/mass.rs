//! A body has the mass that `BodyMass` gives it (REQ-PHYS-040).

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use crate::rapier::dynamics::{MassProperties, RigidBody, RigidBodyAdditionalMassProps};
use vibe_core::ecs::{Active, Entity, Query, RemovedComponents, ResMut};

use crate::components::{BodyMass, Collider};
use crate::order::by_entity;
use crate::world::PhysicsWorld;

/// Gives the body of each entity with a `BodyMass` the mass, the centre of mass and the
/// inertia of the component, and takes the mass of its collider away. A body that lost the
/// component takes its mass from the density of its collider again.
///
/// It looks at what the library holds, and writes only where that differs. So a body that
/// was made after the component has it, and so has a collider that was changed.
pub fn sync_body_mass(
    mut world: ResMut<PhysicsWorld>,
    given: Query<(Entity, &BodyMass), Active>,
    mut removed: RemovedComponents<BodyMass>,
    colliders: Query<&Collider>,
) {
    for entity in by_entity(removed.read(), |entity| *entity) {
        if given.get(entity).is_some() {
            continue;
        }
        let density = colliders.get(entity).map(|collider| collider.density);
        take_away(&mut world, entity, density);
    }
    for (entity, mass) in by_entity(given.iter(), |found| found.0) {
        give(&mut world, entity, mass);
    }
}

/// The mass of the component as the library holds one.
fn of(mass: &BodyMass) -> MassProperties {
    MassProperties::new(mass.centre, mass.mass, mass.inertia)
}

/// Whether the body has exactly this mass added to that of its colliders.
fn has(body: &RigidBody, wanted: &MassProperties) -> bool {
    let added = body.mass_properties().additional_local_mprops.as_deref();
    matches!(added, Some(RigidBodyAdditionalMassProps::MassProps(have)) if have == wanted)
}

fn give(world: &mut PhysicsWorld, entity: Entity, mass: &BodyMass) {
    let wanted = of(mass);
    let Some(body) = world.body_mut(entity) else {
        return;
    };
    let mut is_changed = !has(body, &wanted);
    if is_changed {
        body.set_additional_mass_properties(wanted, true);
    }
    let handle = world.collider_handle(entity);
    let collider = handle.and_then(|handle| world.colliders.get_mut(handle));
    if let Some(collider) = collider.filter(|collider| collider.density() != 0.0) {
        collider.set_density(0.0);
        is_changed = true;
    }
    if is_changed {
        count_at_once(world, entity);
    }
}

fn take_away(world: &mut PhysicsWorld, entity: Entity, density: Option<f32>) {
    if let Some(body) = world.body_mut(entity) {
        body.set_additional_mass_properties(MassProperties::default(), true);
    }
    let handle = world.collider_handle(entity);
    let collider = handle.and_then(|handle| world.colliders.get_mut(handle));
    if let (Some(collider), Some(density)) = (collider, density) {
        collider.set_density(density);
    }
    count_at_once(world, entity);
}

/// Makes the body count its mass now. The library would count it in its next step: until
/// then an impulse of this step, which is applied before the step, would move the body by
/// the mass that it had before.
fn count_at_once(world: &mut PhysicsWorld, entity: Entity) {
    let Some(handle) = world.body_handle(entity) else {
        return;
    };
    let PhysicsWorld {
        bodies, colliders, ..
    } = world;
    if let Some(body) = bodies.get_mut(handle) {
        body.recompute_mass_properties_from_colliders(colliders);
    }
}
