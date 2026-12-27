//! The kart: its numbers, as its build sheet gives them.

use vibe_engine::physics::{BodyMass, Collider, GripSharing, Vehicle, Wheel};
use vibe_engine::prelude::*;

use crate::track::surface;

/// The mass, in kg.
pub const MASS: f32 = 190.0;
/// From the front axle to the rear axle, in metres.
pub const WHEELBASE: f32 = 1.2;
/// Between the two front wheels, in metres.
pub const FRONT_TRACK: f32 = 1.22;
/// Between the two rear wheels, in metres.
pub const REAR_TRACK: f32 = 1.26;
/// The radius of a tyre, in metres.
pub const TYRE: f32 = 0.3;
/// The grip of the tyres on the deck.
pub const DECK_GRIP: f32 = 1.55;
/// The grip that the tyres are given in a drift, so that the kart holds the bend that the
/// rule of the drift asks for (18.5 m/s²).
pub const DRIFT_GRIP: f32 = 2.1;

/// One wheel: where it is to the right of and before the middle of the kart.
fn wheel(right: f32, forward: f32) -> Wheel {
    Wheel {
        centre: Vec3::new(right, TYRE, -forward),
        radius: TYRE,
        rest_load: 466.0,
        spring: 12_000.0,
        damper: 850.0,
        droop: 0.035,
        bump: 0.065,
        second_spring: 60_000.0,
        second_from: 0.05,
        peak_slip: 0.0,
    }
}

/// The wheels and the tyres: front left, front right, rear left, rear right. The origin of
/// the kart is on the road, in the middle between its axles.
#[must_use]
pub fn tune() -> Vehicle {
    let (front, rear, axle) = (FRONT_TRACK / 2.0, REAR_TRACK / 2.0, WHEELBASE / 2.0);
    let mut grip = vec![DECK_GRIP; 4];
    grip[usize::from(surface::RUNOFF)] = 0.8;
    grip[1] = 1.4;
    Vehicle {
        wheels: vec![
            wheel(-front, axle),
            wheel(front, axle),
            wheel(-rear, -axle),
            wheel(rear, -axle),
        ],
        grip,
        sharing: GripSharing::SideFirst { margin: 0.94 },
        ..Vehicle::default()
    }
}

/// The mass: its centre is 0.27 m over the road, and it turns about its three axes
/// against 90, 99 and 72 kg·m².
#[must_use]
pub fn mass() -> BodyMass {
    BodyMass::new(MASS, Vec3::new(90.0, 99.0, 72.0)).with_centre(Vec3::new(0.0, 0.27, 0.0))
}

/// The shell: a box of 1.6 m by 1.92 m whose floor is 0.15 m over the road, 1 m high.
#[must_use]
pub fn shell() -> Collider {
    Collider::cuboid(0.8, 0.5, 0.96).with_local_pose(Vec3::new(0.0, 0.65, 0.0), Vec3::ZERO)
}
