//! The copper two-seater: its numbers, as its build sheet gives them.
//!
//! The origin of the car is on the road, in the middle between its axles. Its nose is
//! along -Z and its right side along +X.

use vibe_engine::physics::{BodyMass, Collider, GripSharing, Vehicle, Wheel};
use vibe_engine::prelude::*;

use crate::road::surface;

/// The loaded mass, in kg.
pub const MASS: f32 = 1425.0;
/// The part of the weight on the front axle.
pub const FRONT_SHARE: f32 = 0.43;
/// From the front axle to the rear axle, in metres.
pub const WHEELBASE: f32 = 2.70;
/// Between the two front wheels and between the two rear ones, in metres.
pub const TRACKS: (f32, f32) = (1.642, 1.768);
/// The radius of a front tyre and of a rear one, in metres.
pub const TYRES: (f32, f32) = (0.390, 0.406);
/// The centre of the mass: how far behind the middle of the axles, and how high over the
/// road, in metres.
pub const CENTRE: (f32, f32) = (0.189, 0.46);
/// The body: how wide, how high and how long, and how far its floor is over the road. It
/// is as wide as its rear arches, which stand 0.2 m farther out than the front ones.
pub const BODY: (f32, f32, f32, f32) = (2.208, 1.212, 4.361, 0.12);
/// From the middle between the axles to the nose, in metres. The tail is nearer to it.
pub const NOSE: f32 = 2.438;
/// The grip of the tyres on dry asphalt, on a wet film, in standing water and on gravel.
pub const GRIP: (f32, f32, f32, f32) = (1.16, 0.92, 0.68, 0.5);
/// The pull of the earth, in m/s².
const EARTH: f32 = 9.81;

/// One wheel of an axle: where it is to the right of the middle of the car.
fn wheel(right: f32, is_front: bool) -> Wheel {
    let (radius, share, forward) = if is_front {
        (TYRES.0, FRONT_SHARE, WHEELBASE / 2.0)
    } else {
        (TYRES.1, 1.0 - FRONT_SHARE, -WHEELBASE / 2.0)
    };
    // Springs of 43 and 56 kN/m and dampers of 4.2 and 5.4 kN·s/m. The accepted body stands
    // about 28 mm over its tyres, so the travel ends at 28 mm of bump, and a rubber takes up
    // from 15 mm. The rubber is a model of ours and not a measured part: a second spring of
    // three times the first, 129 and 168 kN/m.
    let (spring, damper, second) = if is_front {
        (43_000.0, 4_200.0, 129_000.0)
    } else {
        (56_000.0, 5_400.0, 168_000.0)
    };
    Wheel {
        centre: Vec3::new(right, radius, -forward),
        radius,
        rest_load: MASS * EARTH * share / 2.0,
        spring,
        damper,
        droop: 0.048,
        bump: 0.028,
        second_spring: second,
        second_from: 0.015,
        peak_slip: 0.0,
    }
}

/// The wheels and the tyres: front left, front right, rear left, rear right.
#[must_use]
pub fn tune() -> Vehicle {
    let (front, rear) = (TRACKS.0 / 2.0, TRACKS.1 / 2.0);
    let mut grip = vec![GRIP.0; 4];
    grip[usize::from(surface::GRAVEL)] = GRIP.3;
    grip[usize::from(surface::STONE)] = GRIP.1;
    grip[usize::from(surface::SLOPE)] = GRIP.3;
    Vehicle {
        wheels: vec![
            wheel(-front, true),
            wheel(front, true),
            wheel(-rear, false),
            wheel(rear, false),
        ],
        grip,
        sharing: sharing(false),
        ..Vehicle::default()
    }
}

/// How a tyre shares its grip. While the car drives, it holds the car in the bend first and
/// drives with what is left, so that full throttle does not turn the car around. While the
/// driver brakes, turning and braking give way by the same part: with the turning first, a
/// brake with the wheel hard over found no grip left and did next to nothing.
#[must_use]
pub fn sharing(brakes: bool) -> GripSharing {
    if brakes {
        GripSharing::InProportion
    } else {
        GripSharing::SideFirst { margin: 0.94 }
    }
}

/// The mass: its centre is 0.46 m over the road and 0.189 m behind the middle of the
/// axles, and it turns about its three axes against 2,589 (nose up and down), 2,892 (left
/// and right) and 628 kg·m² (rolling).
#[must_use]
pub fn mass() -> BodyMass {
    BodyMass::new(MASS, Vec3::new(2589.0, 2892.0, 628.0))
        .with_centre(Vec3::new(0.0, CENTRE.1, CENTRE.0))
}

/// How far the middle of the body is before the middle between the axles, in metres.
#[must_use]
pub fn overhang() -> f32 {
    NOSE - BODY.2 / 2.0
}

/// The shell that meets walls: a box of the size of the body, its floor 0.12 m over the
/// road, from the nose to the tail.
#[must_use]
pub fn shell() -> Collider {
    let (wide, high, long, floor) = BODY;
    let tall = high - floor;
    Collider::cuboid(wide / 2.0, tall / 2.0, long / 2.0)
        .with_local_pose(Vec3::new(0.0, floor + tall / 2.0, -overhang()), Vec3::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheels_carry_the_weight_of_the_car_43_to_57() {
        let tune = tune();
        let loads: Vec<f32> = tune.wheels.iter().map(|wheel| wheel.rest_load).collect();
        let all: f32 = loads.iter().sum();
        assert!((all - MASS * EARTH).abs() < 0.5, "{all}");
        assert!(((loads[0] + loads[1]) / all - 0.43).abs() < 1.0e-4);
        // The centre of the mass is where those loads balance: 43% of the wheelbase before
        // the rear axle.
        let before_the_rear = WHEELBASE / 2.0 - CENTRE.0;
        assert!((before_the_rear / WHEELBASE - 0.43).abs() < 1.0e-3);
    }

    #[test]
    fn the_wheels_stand_on_the_road_at_the_tracks_and_the_wheelbase() {
        let wheels = tune().wheels;
        assert_eq!(wheels.len(), 4);
        assert!((wheels[1].centre.x - wheels[0].centre.x - 1.642).abs() < 1.0e-6);
        assert!((wheels[3].centre.x - wheels[2].centre.x - 1.768).abs() < 1.0e-6);
        assert!((wheels[2].centre.z - wheels[0].centre.z - 2.70).abs() < 1.0e-6);
        for wheel in &wheels {
            assert!((wheel.centre.y - wheel.radius).abs() < 1.0e-6);
        }
    }
}
