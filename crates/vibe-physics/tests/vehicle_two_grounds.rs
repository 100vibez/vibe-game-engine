//! What a wheel tells that stands on two grounds at once: a road, and a bank whose load
//! fades (REQ-PHYS-042, criterion 19; issue #1712).

mod common;
mod kart;
mod walls;

use common::*;
use glam::Vec3;
use kart::*;
use vibe_core::Transform;
use vibe_physics::prelude::*;
use walls::*;

#[test]
fn req_phys_042_a_wheel_on_two_grounds_names_the_one_that_carries_more() {
    // The kart comes down at 3 m/s with the front wheel on the right at the end of its bump
    // on a bank, and a road under the bank where the wheel is at rest. At 58.6 degrees the
    // bank carries 47 % of its load, and that is the stop at the end of the bump: many times
    // what the road carries. So the wheel tells of the bank: its kind, the travel there, and
    // where it is touched.
    for degrees in [58.0, 58.5, 58.6, 59.0] {
        let mut app = app();
        let road = road(&mut app, Vec3::ZERO);
        app.world_mut().insert(road, SurfaceKind(1));
        let through = nearest_to_the_tyre(degrees, 0.365, 0.295);
        let bank = (Transform::IDENTITY, bank_from(0.0, degrees, through));
        let bank = app.world_mut().spawn(bank);
        app.world_mut().insert(bank, SurfaceKind(3));
        steps(&mut app, 1);
        let entity = kart(&mut app, Vec3::ZERO);
        let falling = Velocity::linear(Vec3::NEG_Y * 3.0);
        app.world_mut().insert(entity, falling);
        steps(&mut app, 1);
        let wheel = state(&app, entity).wheels[1];
        let told = format!("at {degrees} degrees: {wheel:?}");
        assert!(wheel.load > 3.0 * REST_LOAD, "{told}");
        assert_eq!(wheel.ground, Some(bank), "{told}");
        assert_eq!(wheel.surface, SurfaceKind(3), "{told}");
        assert!((wheel.travel - 0.065).abs() < 1.0e-3, "{told}");
        assert!(wheel.point.y > 0.1 && wheel.normal.y < 0.6, "{told}");
    }
}

#[test]
fn req_phys_042_a_wheel_on_two_grounds_rolls_by_the_one_that_it_names() {
    // A bank goes along with the kart at 3 m/s, so that the wheel stands still on it, and
    // rolls on the road under it. Just before the limit the bank carries next to nothing and
    // the wheel names the road: it rolls 5 radians in 1.5 m, as it does just after the limit.
    for degrees in [59.9, 59.999, 60.001] {
        let mut app = app();
        let road = road(&mut app, Vec3::ZERO);
        let through = nearest_to_the_tyre(degrees, 0.31, 0.3);
        app.world_mut().spawn((
            Transform::IDENTITY,
            RigidBodyType::KinematicVelocityBased,
            bank_from(0.0, degrees, through),
            Velocity::linear(Vec3::NEG_Z * 3.0),
        ));
        steps(&mut app, 1);
        let entity = kart_at_speed(&mut app, Vec3::ZERO, 3.0);
        for _ in 0..30 {
            steps(&mut app, 1);
            let wheel = state(&app, entity).wheels[1];
            assert_eq!(wheel.ground, Some(road), "at {degrees} degrees: {wheel:?}");
        }
        for wheel in &state(&app, entity).wheels {
            let told = format!("at {degrees} degrees: {} rad", wheel.rolled);
            assert!((wheel.rolled - 5.0).abs() < 0.03, "{told}");
        }
    }
}
