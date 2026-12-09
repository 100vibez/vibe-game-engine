//! The components that change how a body moves and which colliders touch
//! (REQ-PHYS-008, REQ-PHYS-009).
//!
//! A body or a collider is created with them. Afterwards a component that is added or
//! changed is written, and one that is removed gives its default back.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

#[cfg(all(feature = "2d", not(feature = "3d")))]
use rapier2d as rapier;
#[cfg(feature = "3d")]
use rapier3d as rapier;

use rapier::dynamics::{LockedAxes as LibraryLockedAxes, RigidBody};
use rapier::geometry::{Group, InteractionGroups, InteractionTestMode};
use vibe_core::ecs::{Changed, Component, Entity, Query, RemovedComponents, ResMut};

use crate::components::{Ccd, CollisionGroups, Damping, GravityScale, LockedAxes};
use crate::world::PhysicsWorld;

/// The components of an entity that change how its body moves.
pub(crate) type Modifiers = (
    Option<&'static GravityScale>,
    Option<&'static Damping>,
    Option<&'static LockedAxes>,
    Option<&'static Ccd>,
);

/// Gives a new body what the components of its entity ask for.
pub(crate) fn apply_all(
    body: &mut RigidBody,
    (gravity, damping, locked, ccd): (
        Option<&GravityScale>,
        Option<&Damping>,
        Option<&LockedAxes>,
        Option<&Ccd>,
    ),
) {
    set_gravity_scale(body, gravity);
    set_damping(body, damping);
    set_locked_axes(body, locked);
    set_ccd(body, ccd);
}

/// Writes `GravityScale`, `Damping`, `LockedAxes` and `Ccd` to the body of their entity
/// when one of them was added or changed, and the default when one was removed: gravity
/// scale 1, no damping, no locked axis, CCD off.
#[allow(clippy::too_many_arguments)]
pub fn sync_body_modifiers(
    mut world: ResMut<PhysicsWorld>,
    gravity: Query<(Entity, &GravityScale), Changed<GravityScale>>,
    damping: Query<(Entity, &Damping), Changed<Damping>>,
    locked: Query<(Entity, &LockedAxes), Changed<LockedAxes>>,
    ccd: Query<(Entity, &Ccd), Changed<Ccd>>,
    mut no_gravity: RemovedComponents<GravityScale>,
    mut no_damping: RemovedComponents<Damping>,
    mut no_locked: RemovedComponents<LockedAxes>,
    mut no_ccd: RemovedComponents<Ccd>,
) {
    write(&mut world, &gravity, &mut no_gravity, set_gravity_scale);
    write(&mut world, &damping, &mut no_damping, set_damping);
    write(&mut world, &locked, &mut no_locked, set_locked_axes);
    write(&mut world, &ccd, &mut no_ccd, set_ccd);
}

/// Writes one kind of component: first the default for the entities that lost it, then
/// the value for those that have a new one. An entity that lost it and got it again in
/// the same frame is in both lists.
fn write<T: Component>(
    world: &mut PhysicsWorld,
    changed: &Query<(Entity, &T), Changed<T>>,
    removed: &mut RemovedComponents<T>,
    set: fn(&mut RigidBody, Option<&T>),
) {
    for entity in removed.read() {
        if let Some(body) = world.body_mut(entity) {
            set(body, None);
        }
    }
    for (entity, value) in changed.iter() {
        if let Some(body) = world.body_mut(entity) {
            set(body, Some(value));
        }
    }
}

fn set_gravity_scale(body: &mut RigidBody, scale: Option<&GravityScale>) {
    body.set_gravity_scale(scale.map_or(1.0, |scale| scale.0), true);
}

fn set_damping(body: &mut RigidBody, damping: Option<&Damping>) {
    body.set_linear_damping(damping.map_or(0.0, |damping| damping.linear));
    body.set_angular_damping(damping.map_or(0.0, |damping| damping.angular));
}

fn set_ccd(body: &mut RigidBody, ccd: Option<&Ccd>) {
    body.enable_ccd(matches!(ccd, Some(Ccd::Enabled)));
}

#[cfg(feature = "3d")]
fn set_locked_axes(body: &mut RigidBody, locked: Option<&LockedAxes>) {
    let mut axes = LibraryLockedAxes::empty();
    if let Some(locked) = locked {
        axes.set(
            LibraryLockedAxes::TRANSLATION_LOCKED_X,
            locked.translation_x,
        );
        axes.set(
            LibraryLockedAxes::TRANSLATION_LOCKED_Y,
            locked.translation_y,
        );
        axes.set(
            LibraryLockedAxes::TRANSLATION_LOCKED_Z,
            locked.translation_z,
        );
        axes.set(LibraryLockedAxes::ROTATION_LOCKED_X, locked.rotation_x);
        axes.set(LibraryLockedAxes::ROTATION_LOCKED_Y, locked.rotation_y);
        axes.set(LibraryLockedAxes::ROTATION_LOCKED_Z, locked.rotation_z);
        // The library stops pushing a body along a locked axis, and lets it keep the
        // speed it has there. A locked axis is one the body does not move on.
        let (mut linear, mut angular) = (*body.linvel(), *body.angvel());
        let translations = [
            locked.translation_x,
            locked.translation_y,
            locked.translation_z,
        ];
        let rotations = [locked.rotation_x, locked.rotation_y, locked.rotation_z];
        for axis in 0..3 {
            if translations[axis] {
                linear[axis] = 0.0;
            }
            if rotations[axis] {
                angular[axis] = 0.0;
            }
        }
        body.set_linvel(linear, false);
        body.set_angvel(angular, false);
    }
    body.set_locked_axes(axes, true);
}

#[cfg(all(feature = "2d", not(feature = "3d")))]
fn set_locked_axes(body: &mut RigidBody, locked: Option<&LockedAxes>) {
    let mut axes = LibraryLockedAxes::empty();
    if let Some(locked) = locked {
        axes.set(
            LibraryLockedAxes::TRANSLATION_LOCKED_X,
            locked.translation_x,
        );
        axes.set(
            LibraryLockedAxes::TRANSLATION_LOCKED_Y,
            locked.translation_y,
        );
        axes.set(LibraryLockedAxes::ROTATION_LOCKED, locked.rotation);
        // As in three dimensions: a body does not keep its speed on a locked axis.
        let mut linear = *body.linvel();
        if locked.translation_x {
            linear.x = 0.0;
        }
        if locked.translation_y {
            linear.y = 0.0;
        }
        body.set_linvel(linear, false);
        if locked.rotation {
            body.set_angvel(0.0, false);
        }
    }
    body.set_locked_axes(axes, true);
}

/// The groups of the library for a component. An entity without the component is in
/// every group and touches every group.
pub(crate) fn interaction_groups(groups: Option<&CollisionGroups>) -> InteractionGroups {
    let (memberships, filters) = groups.map_or((u32::MAX, u32::MAX), |groups| {
        (groups.memberships, groups.filters)
    });
    InteractionGroups::new(
        Group::from_bits_truncate(memberships),
        Group::from_bits_truncate(filters),
        InteractionTestMode::And,
    )
}

/// Writes `CollisionGroups` to the collider of its entity when it was added or changed,
/// and every group when it was removed.
pub fn sync_collision_groups(
    mut world: ResMut<PhysicsWorld>,
    changed: Query<(Entity, &CollisionGroups), Changed<CollisionGroups>>,
    mut removed: RemovedComponents<CollisionGroups>,
) {
    for entity in removed.read() {
        world.set_collision_groups(entity, interaction_groups(None));
    }
    for (entity, groups) in changed.iter() {
        world.set_collision_groups(entity, interaction_groups(Some(groups)));
    }
}
