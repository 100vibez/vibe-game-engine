//! The ground under a wheel (REQ-PHYS-042).

use crate::rapier::geometry::Ball;
use crate::rapier::math::Pose;
use crate::rapier::pipeline::QueryFilter as LibraryFilter;
use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;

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
}

/// The ground under a wheel, between the end of its bump and the end of its droop.
///
/// A ball of the size of the tyre is cast down along the up axis of the body. A ball rolls
/// over the edge between two faces of a road with a normal that turns from one to the
/// other, where a ray would jump. Ground steeper than `least_cosine` allows is a wall
/// beside the wheel: then a ray under the centre of the wheel looks for the ground, which
/// the ball touched later than the wall.
pub(super) fn ground_under(
    world: &PhysicsWorld,
    filter: LibraryFilter<'_>,
    frame: &Frame,
    wheel: &Wheel,
    least_cosine: f32,
) -> Option<Touch> {
    let top = frame.origin + turned(frame.rotation, wheel.centre) + frame.up * wheel.bump;
    let reach = wheel.bump + wheel.droop;
    let ball = Ball::new(wheel.radius);
    let start = Pose::from_parts(top, Quat::IDENTITY);
    let hit = world.first_touched(&ball, &start, -frame.up, reach, filter)?;
    if hit.normal.dot(frame.up) >= least_cosine {
        return Some(Touch {
            entity: hit.entity,
            travel: wheel.bump - hit.distance,
            point: hit.point,
            normal: hit.normal,
        });
    }
    let longest = reach + wheel.radius;
    let hit = world.first_on_ray(top, -frame.up, longest, true, filter)?;
    let cosine = hit.normal.dot(frame.up);
    if cosine < least_cosine {
        return None;
    }
    // How far the ball goes down until it touches the face that the ray met.
    let down = (hit.distance - wheel.radius / cosine).max(0.0);
    (down <= reach).then_some(Touch {
        entity: hit.entity,
        travel: wheel.bump - down,
        point: hit.point,
        normal: hit.normal,
    })
}
