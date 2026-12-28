//! The two cameras: behind the car, and from the driver's seat.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use glam::Mat3;
use vibe_engine::core::{Pose, StepPoses};
use vibe_engine::ecs::{Entity, Query, Res, ResMut, Without};
use vibe_engine::physics::Velocity;
use vibe_engine::prelude::*;

use crate::game::Car;

/// How far behind the middle of the car the camera is, and how far over it, in metres.
const PLACE: (f32, f32) = (5.7, 1.72);
/// Where the camera looks: how far ahead of the car, and how far over the road, in metres.
const AIM: (f32, f32) = (18.0, 0.55);
/// How much of the way from where the car goes to where its nose points the camera looks.
const TO_NOSE: f32 = 0.45;
/// How much of the lean of the car the camera takes.
const LEAN: f32 = 0.25;
/// The seconds in which the place and the heading of the camera follow.
const TIMES: (f32, f32) = (0.08, 0.15);
/// The angle of view from top to bottom, in degrees: at rest, and from 35 m/s on.
const VIEW: (f32, f32, f32) = (43.0, 49.0, 35.0);
/// The eye of the driver in the car: to the right of its middle, over the road, and
/// behind the middle of the axles, in metres. And its angle of view, in degrees.
const SEAT: (Vec3, f32) = (Vec3::new(-0.36, 1.02, 0.18), 58.0);

/// What the camera keeps from frame to frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Chase {
    /// Where it looks along the ground, of length one. Zero before the first frame.
    heading: Vec3,
    /// Where it is.
    place: Vec3,
    /// It looks from the driver's seat, not from behind the car.
    pub from_the_seat: bool,
    /// It looks at the car from its right side.
    pub from_the_side: bool,
}
resource!(Chase);

/// Where the body of the car is in the picture, and how it is turned: between its two last
/// steps, as the engine draws it.
#[must_use]
pub fn drawn(poses: &StepPoses, fixed: &FixedTime, car: Entity, transform: &Transform) -> Pose {
    let drawn = poses.drawn(car, transform, fixed.interpolation());
    drawn.unwrap_or(Pose::of(transform))
}

/// Puts the camera behind the car: 5.7 m back and 1.72 m up, looking 18 m ahead along
/// where the car goes, nearly half towards where its nose points. Or in the driver's seat,
/// turning and leaning with the body.
pub fn follow(
    time: Res<Time>,
    mut chase: ResMut<Chase>,
    poses: Res<StepPoses>,
    fixed: Res<FixedTime>,
    cars: Query<(Entity, &Car, &Transform, &Velocity)>,
    mut cameras: Query<(&mut Transform, &mut Camera), Without<Car>>,
) {
    let Some((entity, _, body, velocity)) = cars.iter().next() else {
        return;
    };
    // Where the car is in the picture, not where its last step left it.
    let car = drawn(&poses, &fixed, entity, body);
    let Some((mut transform, mut camera)) = cameras.iter_mut().next() else {
        return;
    };
    let level = |vector: Vec3| Vec3::new(vector.x, 0.0, vector.z);
    let nose = level(car.rotation * Vec3::NEG_Z).normalize_or_zero();
    let going = level(velocity.linear);
    let fast = going.length();
    let going = if fast > 1.0 && going.dot(nose) > 0.0 {
        going / fast
    } else {
        nose
    };
    let wanted = (going * (1.0 - TO_NOSE) + nose * TO_NOSE).normalize_or(nose);
    let part = |seconds: f32| 1.0 - (-time.delta_secs() / seconds).exp();
    if chase.heading == Vec3::ZERO {
        chase.heading = wanted;
        chase.place = car.position - wanted * PLACE.0 + Vec3::Y * PLACE.1;
    }
    chase.heading = (chase.heading + (wanted - chase.heading) * part(TIMES.1)).normalize_or(wanted);
    if chase.from_the_seat {
        *camera = Camera::perspective(SEAT.1, 0.05, 4000.0);
        transform.position = car.position + car.rotation * SEAT.0;
        transform.rotation = car.rotation;
        chase.place = car.position - chase.heading * PLACE.0 + Vec3::Y * PLACE.1;
        return;
    }
    let view = VIEW.0 + (VIEW.1 - VIEW.0) * (fast / VIEW.2).clamp(0.0, 1.0);
    *camera = Camera::perspective(view, 0.1, 4000.0);
    let (place, looked_at) = if chase.from_the_side {
        let beside = chase.heading.cross(Vec3::Y) * 6.5;
        (
            car.position + beside + Vec3::Y * 1.2,
            car.position + Vec3::Y * 0.6,
        )
    } else {
        let place = car.position - chase.heading * PLACE.0 + Vec3::Y * PLACE.1;
        (
            place,
            car.position + chase.heading * AIM.0 + Vec3::Y * AIM.1,
        )
    };
    chase.place = chase.place + (place - chase.place) * part(TIMES.0);
    let forward = (looked_at - chase.place).normalize_or(chase.heading);
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let axes = Mat3::from_cols(right, right.cross(forward), -forward);
    let lean = (car.rotation * Vec3::X).y.clamp(-1.0, 1.0).asin() * LEAN;
    transform.position = chase.place;
    transform.rotation = Quat::from_mat3(&axes) * Quat::from_rotation_z(lean);
}
