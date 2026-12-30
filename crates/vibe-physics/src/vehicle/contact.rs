//! The ground under a wheel (REQ-PHYS-042).

use crate::rapier::pipeline::QueryFilter as LibraryFilter;
use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;

use super::carry::{carrying, Carried, Steepest};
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
    /// [`FADE`](super::carry::FADE) degrees of the steepest and on the ground under such.
    pub weight: f32,
    /// What part this is of all that the wheel stands on: one for a wheel on one ground.
    pub part: f32,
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
///
/// Mostly that is one ground. Ground that fades carries a part of the load, and the ground
/// that the ball meets after it carries the rest: then the wheel stands on both. `found` is
/// room for the search, kept from wheel to wheel.
pub(super) fn ground_under<'a>(
    world: &PhysicsWorld,
    filter: LibraryFilter<'_>,
    frame: &Frame,
    wheel: &'a Wheel,
    steepest: &Steepest,
    found: &'a mut Vec<Carried>,
) -> impl Iterator<Item = Touch> + 'a {
    let top = frame.origin + turned(frame.rotation, wheel.centre) + frame.up * wheel.bump;
    let reach = wheel.bump + wheel.droop;
    let sizes = (wheel.radius, reach);
    carrying(world, filter, (top, frame.up), sizes, steepest, found);
    let all: f32 = found.iter().map(|carried| carried.weight).sum();
    found.iter().map(move |carried| Touch {
        entity: carried.entity,
        travel: wheel.bump - carried.distance,
        point: carried.point,
        normal: carried.normal,
        weight: carried.weight,
        part: carried.weight / all,
    })
}
