//! The camera behind the kart.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use glam::Mat3;
use vibe_engine::core::StepPoses;
use vibe_engine::ecs::{Entity, Query, Res, ResMut, Without};
use vibe_engine::physics::Velocity;
use vibe_engine::prelude::*;

use crate::game::Kart;
use crate::shown;

/// How far behind the middle of the kart the camera is, and how far over it, in metres.
const PLACE: (f32, f32) = (4.0, 1.62);
/// For a look at the kart from its right side: how far from it and how far over the road
/// the camera is, and how far over the road it looks, in metres.
const SIDE: (f32, f32, f32) = (3.4, 0.9, 0.45);
/// How far ahead of the kart the camera looks, in metres.
const LEAD: f32 = 12.0;
/// How much of the way from where the kart goes to where its nose points the camera looks.
const TO_NOSE: f32 = 0.2;
/// How much of the lean of the kart the camera takes.
const LEAN: f32 = 0.05;
/// The seconds in which the place and the heading of the camera follow.
const TIMES: (f32, f32) = (0.06, 0.12);
/// The angle of view from top to bottom, in degrees.
const VIEW: f32 = 52.0;

/// What the camera keeps from frame to frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Chase {
    /// Where it looks along the ground, of length one. Zero before the first frame.
    heading: Vec3,
    /// Where it is.
    place: Vec3,
    /// It looks at the kart from its right side, not from behind.
    pub from_the_side: bool,
}
resource!(Chase);

/// Puts the camera behind the kart: 4 m back and 1.62 m up, looking 12 m ahead along where
/// the kart goes, a little towards where its nose points. Or at its right side, looking at
/// it.
pub fn follow(
    time: Res<Time>,
    mut chase: ResMut<Chase>,
    poses: Res<StepPoses>,
    fixed: Res<FixedTime>,
    karts: Query<(Entity, &Kart, &Transform, &Velocity)>,
    mut cameras: Query<(&mut Transform, &mut Camera), Without<Kart>>,
) {
    let Some((entity, driven, body, velocity)) = karts.iter().next() else {
        return;
    };
    // Where the kart is in the picture, not where its last step left it.
    let kart = shown::drawn(&poses, &fixed, entity, body);
    let Some((mut transform, mut camera)) = cameras.iter_mut().next() else {
        return;
    };
    let level = |vector: Vec3| Vec3::new(vector.x, 0.0, vector.z);
    let nose = level(shown::turn(driven, kart.rotation) * Vec3::NEG_Z).normalize_or_zero();
    let going = level(velocity.linear);
    let going = if going.length() > 1.0 {
        going.normalize()
    } else {
        nose
    };
    let wanted = (going * (1.0 - TO_NOSE) + nose * TO_NOSE).normalize_or(nose);
    let part = |seconds: f32| 1.0 - (-time.delta_secs() / seconds).exp();
    if chase.heading == Vec3::ZERO {
        *camera = Camera::perspective(VIEW, 0.1, 2000.0);
        chase.heading = wanted;
        chase.place = kart.position - wanted * PLACE.0 + Vec3::Y * PLACE.1;
    }
    chase.heading = (chase.heading + (wanted - chase.heading) * part(TIMES.1)).normalize_or(wanted);
    let (place, looked_at) = if chase.from_the_side {
        let beside = chase.heading.cross(Vec3::Y) * SIDE.0;
        let place = kart.position + beside + Vec3::Y * SIDE.1;
        (place, kart.position + Vec3::Y * SIDE.2)
    } else {
        let place = kart.position - chase.heading * PLACE.0 + Vec3::Y * PLACE.1;
        (place, kart.position + chase.heading * LEAD)
    };
    chase.place = chase.place + (place - chase.place) * part(TIMES.0);
    let forward = (looked_at - chase.place).normalize_or(chase.heading);
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let axes = Mat3::from_cols(right, right.cross(forward), -forward);
    let lean = (kart.rotation * Vec3::X).y.clamp(-1.0, 1.0).asin() * LEAN;
    transform.position = chase.place;
    transform.rotation = Quat::from_mat3(&axes) * Quat::from_rotation_z(lean);
}
