//! A body on four wheels: it stands on its springs, and it drives and brakes by what is
//! asked of each wheel (REQ-PHYS-042).

mod common;
mod kart;

use common::*;
use glam::Vec3;
use kart::*;
use vibe_core::Transform;
use vibe_physics::prelude::*;

#[test]
fn req_phys_042_a_vehicle_gets_the_components_that_it_lacks() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart(&mut app, Vec3::ZERO);
    let no_body = app.world_mut().spawn((Transform::default(), tune()));

    steps(&mut app, 2);

    assert_eq!(state(&app, entity).wheels.len(), 4);
    let asked = app.world().get::<VehicleDrive>(entity);
    assert_eq!(asked, Some(&VehicleDrive::default()));
    let without_body = app.world().get::<VehicleState>(no_body);
    assert_eq!(without_body, Some(&VehicleState::default()));
}

#[test]
fn req_phys_042_a_vehicle_stands_at_rest_on_its_springs() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart(&mut app, Vec3::ZERO);

    steps(&mut app, 20);

    let place = body_position(&app, entity);
    assert!(place.abs().max_element() < 1.0e-3, "it moved to {place}");
    assert_eq!(state(&app, entity).grounded(), 4);
    for wheel in &state(&app, entity).wheels {
        assert!(wheel.travel.abs() < 1.0e-3, "travel {}", wheel.travel);
        assert!(
            (wheel.load - REST_LOAD).abs() < 0.01 * REST_LOAD,
            "{} N",
            wheel.load
        );
        assert!((wheel.normal - Vec3::Y).length() < 1.0e-5);
        assert!(wheel.point.y.abs() < 1.0e-3);
    }
}

#[test]
fn req_phys_042_a_wheel_in_the_air_carries_nothing() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart(&mut app, Vec3::Y);

    steps(&mut app, 6);

    assert_eq!(state(&app, entity).grounded(), 0);
    for wheel in &state(&app, entity).wheels {
        assert_eq!((wheel.travel, wheel.load), (-0.035, 0.0));
    }
    // It falls as any body does.
    let falling = body(&app, entity).linvel().y;
    assert!((falling + G * 0.1).abs() < 1.0e-3, "{falling} m/s");
}

#[test]
fn req_phys_042_a_heavier_body_stands_lower_on_the_second_spring() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart(&mut app, Vec3::ZERO);
    let heavy = BodyMass {
        mass: 3.0 * MASS,
        ..mass()
    };
    app.world_mut().insert(entity, heavy);

    steps(&mut app, 240);

    // Each wheel carries 1398 N. The first spring gives 466 N + 12 kN/m: 1066 N at 50 mm.
    // From there both give 72 kN/m: 4.6 mm more.
    for wheel in &state(&app, entity).wheels {
        assert!(
            (wheel.travel - 0.0546).abs() < 1.0e-3,
            "travel {}",
            wheel.travel
        );
    }
}

#[test]
fn req_phys_042_the_end_of_the_bump_stops_the_body_without_a_bounce() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    // The wheels touch the road when the body is 35 mm up. From 0.46 m over that, the
    // body arrives at 3 m/s.
    let entity = kart(&mut app, Vec3::Y * 0.495);

    let mut lowest = f32::MAX;
    let mut landed = false;
    for _ in 0..180 {
        steps(&mut app, 1);
        lowest = lowest.min(body_position(&app, entity).y);
        let grounded = state(&app, entity).grounded();
        assert!(!landed || grounded == 4, "it left the road again");
        landed |= grounded == 4;
    }

    assert!(landed);
    // The springs alone let it through: it reaches the end of the bump, and stops there.
    assert!(lowest < -0.060, "it went down to {lowest} only");
    assert!(lowest > -0.066, "it went down to {lowest}");
    let place = body_position(&app, entity).y;
    assert!(place.abs() < 1.0e-3, "it rests at {place}");
}

#[test]
fn req_phys_042_the_drive_of_the_wheels_speeds_the_body_up_by_its_mass() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart(&mut app, Vec3::ZERO);
    steps(&mut app, 1);

    // 7 m/s² for 190 kg, from four wheels.
    let drive = MASS * 7.0 / 4.0;
    ask_all(
        &mut app,
        entity,
        WheelDrive {
            drive,
            ..WheelDrive::default()
        },
    );
    steps(&mut app, 60);

    let speed = body(&app, entity).linvel();
    assert!((speed.z + 7.0).abs() < 0.07, "{speed} m/s after a second");
    assert!(speed.x.abs() < 1.0e-3 && speed.y.abs() < 0.05);
    for wheel in &state(&app, entity).wheels {
        assert!((wheel.forward_force - drive).abs() < 1.0e-2);
        assert!((wheel.speed - 7.0).abs() < 0.1, "{} m/s", wheel.speed);
    }
}

#[test]
fn req_phys_042_the_brakes_stop_the_body_and_hold_it() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart_at_speed(&mut app, Vec3::ZERO, 20.0);

    // 10 m/s²: 1900 N. The body leans on its front wheels while it brakes, so they get
    // more of it than the rear wheels.
    let brake = |brake| WheelDrive {
        brake,
        ..WheelDrive::default()
    };
    ask(&mut app, entity, brake(620.0), brake(330.0));
    steps(&mut app, 60);
    let speed = body(&app, entity).linvel().z;
    assert!((speed + 10.0).abs() < 0.1, "{speed} m/s after a second");

    // The body rocks back on its springs when it stops; no wheel rolls back.
    for _ in 0..120 {
        steps(&mut app, 1);
        for wheel in &state(&app, entity).wheels {
            assert!(
                wheel.speed > -1.0e-3,
                "a wheel rolls back at {}",
                wheel.speed
            );
        }
    }
    let speed = body(&app, entity).linvel().length();
    assert!(speed < 1.0e-3, "it still moves at {speed} m/s");
    // From 20 m/s at 10 m/s²: 20 m.
    let way = -body_position(&app, entity).z;
    assert!((way - 20.0).abs() < 0.3, "it stopped after {way} m");
}

#[test]
fn req_phys_042_a_vehicle_at_rest_sleeps_until_a_wheel_is_asked_to_drive() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart(&mut app, Vec3::ZERO);

    steps(&mut app, 120);
    assert!(body(&app, entity).is_sleeping());

    ask_all(
        &mut app,
        entity,
        WheelDrive {
            drive: 300.0,
            ..WheelDrive::default()
        },
    );
    steps(&mut app, 30);

    assert!(!body(&app, entity).is_sleeping());
    let speed = -body(&app, entity).linvel().z;
    assert!(speed > 2.0, "{speed} m/s");
}

#[test]
fn req_phys_042_a_wheel_rolls_by_the_way_that_it_went() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart_at_speed(&mut app, Vec3::ZERO, 3.0);

    steps(&mut app, 30);

    // 1.5 m on a wheel of 0.3 m: 5 radians.
    for wheel in &state(&app, entity).wheels {
        assert!((wheel.rolled - 5.0).abs() < 0.02, "{} rad", wheel.rolled);
    }
}
