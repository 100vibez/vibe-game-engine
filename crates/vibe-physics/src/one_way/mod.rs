//! Colliders that are solid from one side only, in 2D (REQ-PHYS-031, ADR-0113).
//!
//! One rule serves the bodies of the simulation and the characters: a one-way collider holds
//! a body that is wholly on its solid side, within [`TOLERANCE`], and nothing else. A body
//! that comes from below, from the side, or that is partly in the collider passes through
//! it, until it is wholly on the solid side again. For the bodies of the simulation the rule
//! is a hook of the library that drops the contacts of the step (`hooks.rs`); for a
//! character it is a filter of its queries (`character.rs`).

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

mod character;
mod hooks;

pub(crate) use character::{drop_rise, drop_through, Holds};
pub(crate) use hooks::OneWayHooks;

use glam::Vec2;
use serde::{Deserialize, Serialize};
use vibe_core::ecs::{Entity, Query, ResMut, With};

use crate::rapier::geometry::Shape;
use crate::rapier::math::Pose;
use crate::rapier::pipeline::ActiveHooks;
use crate::world::PhysicsWorld;

/// How far, in units of the world, a body can be in a one-way collider and still count as
/// on its solid side: more than a body that rests on the collider sinks into it.
pub(crate) const TOLERANCE: f32 = 0.01;

/// Makes the collider of its entity solid from one side only.
///
/// A body or a character that is wholly on the side that `normal` points to is held by the
/// collider, as by any other. From anywhere else it passes through: a platform that a body
/// jumps through from below and stands on from above. A body that is partly in the
/// collider passes through it, also when it moves towards the solid side, so a body that
/// started through goes on through.
///
/// Any shape can be one-way, also `ColliderShape::Segments`. A one-way collider still
/// sends `CollisionStarted` while a body passes through it, and the ray and shape casts of
/// [`PhysicsWorld`] still hit it from every side.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OneWay {
    /// The direction out of the solid side, in the frame of the entity: it turns with the
    /// collider. Default +Y, a platform that holds what is over it. A normal of length
    /// zero makes the collider solid from every side.
    pub normal: Vec2,
}

impl Default for OneWay {
    fn default() -> Self {
        Self { normal: Vec2::Y }
    }
}

impl OneWay {
    /// A collider that holds what is on the side of `normal`.
    #[must_use]
    pub fn new(normal: Vec2) -> Self {
        Self { normal }
    }
}

/// While a body or a character has it, no collider with [`OneWay`] holds it: it drops
/// through a platform that it stands on. Once the component is removed, a body that is
/// partly in a one-way collider goes on through it.
///
/// A character can also ask for one drop with `CharacterMotion::drop`.
///
/// A scene file writes it `{}`, as other components without fields.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "NoFields", into = "NoFields")]
pub struct PassOneWay;

/// How [`PassOneWay`] is written: an object without fields.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct NoFields {}

impl From<NoFields> for PassOneWay {
    fn from(_: NoFields) -> Self {
        Self
    }
}

impl From<PassOneWay> for NoFields {
    fn from(_: PassOneWay) -> Self {
        Self {}
    }
}

vibe_core::component!(OneWay);
vibe_core::component!(PassOneWay);

/// Tells the simulation and the characters which colliders are one-way and which bodies
/// pass them, from [`OneWay`] and [`PassOneWay`]. It reads them again in each step, so a
/// collider that was made again, or a component that was added, changed or removed, counts
/// from the step in which it runs.
pub fn sync_one_way(
    mut world: ResMut<PhysicsWorld>,
    sides: Query<(Entity, &OneWay)>,
    passing: Query<Entity, With<PassOneWay>>,
) {
    let world = &mut *world;
    world.one_way.clear();
    for (entity, side) in crate::order::by_entity(sides.iter(), |found| found.0) {
        let handle = world.entity_to_collider.get(&entity).copied();
        let Some((handle, collider)) =
            handle.and_then(|handle| Some((handle, world.colliders.get_mut(handle)?)))
        else {
            continue;
        };
        let hooks = collider.active_hooks();
        let wanted = ActiveHooks::MODIFY_SOLVER_CONTACTS | ActiveHooks::FILTER_CONTACT_PAIRS;
        if !hooks.contains(wanted) {
            collider.set_active_hooks(hooks | wanted);
        }
        world.one_way.insert(handle, side.normal);
    }
    world.passing.clear();
    for entity in passing.iter() {
        if let Some(handle) = world.entity_to_body.get(&entity).copied() {
            world.passing.insert(handle);
        }
    }
}

/// Whether a one-way collider with `normal` in its frame holds a body: the body is wholly on
/// the solid side of the collider, within [`TOLERANCE`], or was before it `moved`.
pub(crate) fn holds(
    platform: (&dyn Shape, &Pose),
    normal: Vec2,
    body: (&dyn Shape, &Pose),
    moved: Vec2,
) -> bool {
    let normal = platform
        .1
        .rotation
        .transform_vector(normal)
        .normalize_or_zero();
    if normal == Vec2::ZERO {
        return true;
    }
    let top = extent(platform, normal);
    let bottom = -extent(body, -normal);
    let before = bottom - moved.dot(normal);
    bottom.max(before) >= top - TOLERANCE
}

/// Whether a one-way collider with `normal` in its frame may touch a body in a step: the
/// middle of the body along the normal is on the solid side of the collider. The contacts of
/// the step then decide with [`holds`].
pub(crate) fn faces(
    platform: (&dyn Shape, &Pose),
    normal: Vec2,
    body: (&dyn Shape, &Pose),
) -> bool {
    let normal = platform
        .1
        .rotation
        .transform_vector(normal)
        .normalize_or_zero();
    if normal == Vec2::ZERO {
        return true;
    }
    let middle = 0.5 * (extent(body, normal) - extent(body, -normal));
    middle >= extent(platform, normal) - TOLERANCE
}

/// How far a shape at a pose reaches along `direction`: the largest product of `direction`
/// with a point of the shape.
fn extent((shape, pose): (&dyn Shape, &Pose), direction: Vec2) -> f32 {
    if let Some(support) = shape.as_support_map() {
        return support.support_point(pose, direction).dot(direction);
    }
    if let Some(polyline) = shape.as_polyline() {
        let points = polyline.vertices().iter();
        return points
            .map(|point| pose.transform_point(*point).dot(direction))
            .fold(f32::NEG_INFINITY, f32::max);
    }
    let bounds = shape.compute_aabb(pose);
    let (low, high) = (bounds.mins, bounds.maxs);
    let corners = [
        low,
        high,
        Vec2::new(low.x, high.y),
        Vec2::new(high.x, low.y),
    ];
    corners
        .iter()
        .map(|corner| corner.dot(direction))
        .fold(f32::NEG_INFINITY, f32::max)
}
