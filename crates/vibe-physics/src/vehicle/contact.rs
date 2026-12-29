//! The ground under a wheel (REQ-PHYS-042).

use crate::rapier::pipeline::QueryFilter as LibraryFilter;
use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;

use super::carry::{first_carrying, Steepest};
use super::components::Wheel;
use super::math::turned;
use crate::world::PhysicsWorld;

/// Where the body of a vehicle is, and which way is up for it.
pub(super) struct Frame {
    /// The origin of the body, in the world.
    pub origin: Vec3,
    /// The rotation of the body.
    pub rotation: Quat,
    /// The up axis of the body, in the world.
    pub up: Vec3,
}

/// Ground that a wheel stands on.
pub(super) struct Touch {
    /// The entity of the collider.
    pub entity: Entity,
    /// The travel of the wheel there: zero at rest, positive when pressed together.
    pub travel: f32,
    /// Where the tyre touches the ground, in the world.
    pub point: Vec3,
    /// The normal of the ground there, out of the ground.
    pub normal: Vec3,
    /// What part of its load the wheel has there: one, and less on ground within
    /// [`FADE`](super::carry::FADE) degrees of the steepest.
    pub weight: f32,
}

/// The ground under a wheel, between the end of its bump and the end of its droop.
///
/// A ball of the size of the tyre is cast down along the up axis of the body. A ball rolls
/// over the edge between two faces of a road with a normal that turns from one to the
/// other, where a ray would jump.
///
/// Every part that the ball meets on its way answers for itself: each collider, and each
/// triangle of a mesh. A part whose face is steeper than `steepest` allows is a wall beside
/// the wheel: the ball passes it and goes on down, whether it is in the wall or only
/// touches it, and the first part that can carry the wheel is its ground (issue #1712).
/// The face decides, not the direction from the touched point to the ball: at the edge of
/// a wall that direction can lean up like ground. A face seen from behind carries nothing.
pub(super) fn ground_under(
    world: &PhysicsWorld,
    filter: LibraryFilter<'_>,
    frame: &Frame,
    wheel: &Wheel,
    steepest: &Steepest,
) -> Option<Touch> {
    let top = frame.origin + turned(frame.rotation, wheel.centre) + frame.up * wheel.bump;
    let reach = wheel.bump + wheel.droop;
    let sizes = (wheel.radius, reach);
    let carried = first_carrying(world, filter, (top, frame.up), sizes, steepest)?;
    Some(Touch {
        entity: carried.entity,
        travel: wheel.bump - carried.distance,
        point: carried.point,
        normal: carried.normal,
        weight: carried.weight,
    })
}
