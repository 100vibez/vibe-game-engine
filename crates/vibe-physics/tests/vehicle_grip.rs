//! The grip of the tyres of a vehicle: by the load and the kind of the ground, shared
//! between driving and turning; on slopes, beside walls and on ground that moves
//! (REQ-PHYS-041, REQ-PHYS-042).

mod common;
mod kart;

use common::*;
use glam::{Quat, Vec3};
use kart::*;
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// A brake that asks for more than any tyre holds.
const FULL_BRAKE: WheelDrive = WheelDrive {
    steer: 0.0,
    drive: 0.0,
    brake: 5000.0,
    grip: 1.0,
};

/// How fast a kart still goes after it braked from 20 m/s for a second, with all it has.
fn speed_after_a_second_of_braking(app: &mut App, entity: Entity) -> f32 {
    ask_all(app, entity, FULL_BRAKE);
    steps(app, 60);
    -body(app, entity).linvel().z
}

#[test]
fn req_phys_042_a_tyre_holds_no_more_than_its_grip_times_its_load() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart_at_speed(&mut app, Vec3::ZERO, 20.0);

    // 1.55 g: 15.2 m/s².
    let speed = speed_after_a_second_of_braking(&mut app, entity);
    let wanted = 20.0 - GRIP * G;
    assert!((speed - wanted).abs() < 0.02 * GRIP * G, "{speed} m/s");
    for wheel in &state(&app, entity).wheels {
        assert!(
            (wheel.grip_used - 1.0).abs() < 1.0e-3,
            "{}",
            wheel.grip_used
        );
        assert!((wheel.forward_force + GRIP * wheel.load).abs() < 0.01 * wheel.load);
    }
}

#[test]
fn req_phys_041_the_grip_is_that_of_the_kind_of_the_ground() {
    let mut app = app();
    let grass = road(&mut app, Vec3::ZERO);
    app.world_mut().insert(grass, SurfaceKind(1));
    let entity = kart_at_speed(&mut app, Vec3::ZERO, 20.0);

    // The kart has a grip of 0.8 on kind 1: 7.85 m/s².
    let speed = speed_after_a_second_of_braking(&mut app, entity);
    let wanted = 20.0 - 0.8 * G;
    assert!((speed - wanted).abs() < 0.02 * 0.8 * G, "{speed} m/s");
    for wheel in &state(&app, entity).wheels {
        assert_eq!((wheel.ground, wheel.surface), (Some(grass), SurfaceKind(1)));
    }
}

#[test]
fn req_phys_041_a_kind_without_an_entry_has_the_grip_of_kind_zero() {
    let tune = tune();
    assert_eq!(tune.grip_on(SurfaceKind(0)), GRIP);
    assert_eq!(tune.grip_on(SurfaceKind(1)), 0.8);
    assert_eq!(tune.grip_on(SurfaceKind(9)), GRIP);
    let none = Vehicle {
        grip: Vec::new(),
        ..Vehicle::default()
    };
    assert_eq!(none.grip_on(SurfaceKind(0)), 1.0);
}

#[test]
fn req_phys_042_the_grip_that_is_asked_for_scales_the_grip_of_the_tune() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart_at_speed(&mut app, Vec3::ZERO, 20.0);

    let half = WheelDrive {
        grip: 0.5,
        ..FULL_BRAKE
    };
    ask_all(&mut app, entity, half);
    steps(&mut app, 60);

    let speed = -body(&app, entity).linvel().z;
    let wanted = 20.0 - 0.5 * GRIP * G;
    assert!(
        (speed - wanted).abs() < 0.02 * 0.5 * GRIP * G,
        "{speed} m/s"
    );
}

#[test]
fn req_phys_042_steered_wheels_turn_the_body_on_the_circle_of_their_angles() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart_at_speed(&mut app, Vec3::ZERO, 3.0);

    // A circle of 6 m to the left for the middle of the rear axle. The wheelbase is
    // 1.2 m and the front wheels are 0.61 m to each side: the left one is on a circle of
    // 5.39 m and the right one on a circle of 6.61 m.
    let steered = |radius: f32| WheelDrive {
        steer: (1.2 / radius).atan(),
        ..WheelDrive::default()
    };
    let rear = WheelDrive::default();
    let wheels = vec![steered(5.39), steered(6.61), rear, rear];
    app.world_mut().insert(entity, VehicleDrive { wheels });
    steps(&mut app, 120);

    // The body turns to the left, about +Y, by its speed over the radius of its centre,
    // which is 0.6 m in front of the rear axle.
    let body = body(&app, entity);
    let radius = body.linvel().length() / body.angvel().y;
    let wanted = (6.0_f32 * 6.0 + 0.6 * 0.6).sqrt();
    assert!(
        (radius - wanted).abs() < 0.01 * wanted,
        "a circle of {radius} m"
    );
}

#[test]
fn req_phys_042_a_turn_that_asks_for_too_much_slides_at_the_grip() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart_at_speed(&mut app, Vec3::ZERO, 20.0);

    let steered = WheelDrive {
        steer: 0.3,
        ..WheelDrive::default()
    };
    ask(&mut app, entity, steered, WheelDrive::default());

    // At 20 m/s the circle of 3.9 m asks for 100 m/s²; the tyres have 15.2.
    let mut most = 0.0_f32;
    let mut before = Vec3::NEG_Z * 20.0;
    for _ in 0..30 {
        steps(&mut app, 1);
        let speed = body(&app, entity).linvel();
        let change = (speed - before) * 60.0;
        before = speed;
        most = most.max(Vec3::new(change.x, 0.0, change.z).length());
        for wheel in &state(&app, entity).wheels {
            let force = wheel.forward_force.hypot(wheel.side_force);
            assert!(
                force <= GRIP * wheel.load * 1.001,
                "{force} N of {}",
                wheel.load
            );
        }
    }
    assert!(most < 1.05 * GRIP * G, "{most} m/s²");
    assert!(most > 0.9 * GRIP * G, "{most} m/s²");
}

#[test]
fn req_phys_042_a_tyre_with_a_peak_holds_less_under_its_slip_angle() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let mut tune = tune();
    for wheel in &mut tune.wheels {
        wheel.peak_slip = 6.0_f32.to_radians();
    }
    let entity = kart_with(&mut app, Transform::default(), tune);
    // It goes 3 degrees to the right of where it points: half of the peak.
    let aside = 20.0 * 3.0_f32.to_radians().tan();
    let speed = Velocity::linear(Vec3::new(aside, 0.0, -20.0));
    app.world_mut().insert(entity, speed);

    steps(&mut app, 1);

    for wheel in &state(&app, entity).wheels {
        assert!(
            (wheel.slip.to_degrees() - 3.0).abs() < 0.05,
            "{} rad",
            wheel.slip
        );
        let part = -wheel.side_force / (GRIP * wheel.load);
        assert!((part - 0.5).abs() < 0.02, "{part} of its grip");
    }
}

/// How far a kart moved along a road that is turned by `rotation`, after `count` steps
/// with what is asked of its wheels.
fn way_on_a_slope(rotation: Quat, asked: WheelDrive, count: u32) -> Vec3 {
    let mut app = app();
    tilted_road(&mut app, Vec3::ZERO, rotation);
    let entity = kart_with(&mut app, Transform::from_rotation(rotation), tune());
    ask_all(&mut app, entity, asked);
    steps(&mut app, count);
    let moved = rotation.inverse() * body_position(&app, entity);
    Vec3::new(moved.x, 0.0, moved.z)
}

#[test]
fn req_phys_042_a_braked_vehicle_stands_on_a_slope() {
    let brake = WheelDrive {
        brake: 500.0,
        ..WheelDrive::default()
    };
    let nose_down = Quat::from_rotation_x(-10.0_f32.to_radians());
    let moved = way_on_a_slope(nose_down, brake, 300);
    assert!(
        moved.length() < 1.0e-3,
        "it moved by {moved} down the slope"
    );

    // Across a slope the tyres hold it without a brake.
    let leaning = Quat::from_rotation_z(10.0_f32.to_radians());
    let moved = way_on_a_slope(leaning, WheelDrive::default(), 300);
    assert!(
        moved.length() < 1.0e-3,
        "it moved by {moved} across the slope"
    );
}

#[test]
fn req_phys_042_without_a_brake_a_vehicle_rolls_down_a_slope() {
    let nose_down = Quat::from_rotation_x(-10.0_f32.to_radians());
    let moved = way_on_a_slope(nose_down, WheelDrive::default(), 60);
    // g sin(10 degrees) for a second: 0.85 m, forward.
    let wanted = 0.5 * G * 10.0_f32.to_radians().sin();
    assert!(
        (-moved.z - wanted).abs() < 0.03 * wanted,
        "it rolled {moved}"
    );
    assert!(moved.x.abs() < 1.0e-3);
}

#[test]
fn req_phys_042_a_wall_beside_a_wheel_is_not_its_ground() {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    // The tyres on the right reach to x = 0.91 and 0.93 m; the shell ends at 0.8 m.
    let wall = Transform::from_xyz(1.85, 1.0, 0.0);
    app.world_mut()
        .spawn((wall, Collider::cuboid(1.0, 1.0, 5.0)));
    let entity = kart(&mut app, Vec3::ZERO);

    steps(&mut app, 30);

    let place = body_position(&app, entity);
    assert!(place.abs().max_element() < 1.0e-3, "it moved to {place}");
    for wheel in &state(&app, entity).wheels {
        assert!(wheel.travel.abs() < 1.0e-3, "travel {}", wheel.travel);
        assert!((wheel.normal - Vec3::Y).length() < 1.0e-5);
    }
}

/// A wall of triangles in the plane x = 0.85 m, from the road up to 2 m and 40 m long: cells
/// of one metre, two triangles each. The diagonal of a cell passes every height of a wheel.
fn wall_of_triangles() -> Collider {
    let (along, up) = (40_u32, 2_u32);
    let mut vertices = Vec::new();
    for row in 0..=up {
        for column in 0..=along {
            vertices.push(Vec3::new(0.85, row as f32, 10.0 - column as f32));
        }
    }
    let mut indices = Vec::new();
    for row in 0..up {
        for column in 0..along {
            let near = row * (along + 1) + column;
            let far = near + along + 1;
            indices.push([near, near + 1, far + 1]);
            indices.push([near, far + 1, far]);
        }
    }
    Collider::new(ColliderShape::TriMesh { vertices, indices })
}

/// A kart whose wheels stand 0.1 m further out: the tyres on the right reach to x = 1.01 and
/// 1.03 m, and the shell still ends at 0.8 m.
fn wide_kart(app: &mut App, speed: f32) -> Entity {
    let mut tune = tune();
    for wheel in &mut tune.wheels {
        wheel.centre.x += 0.1 * wheel.centre.x.signum();
    }
    let entity = kart_with(app, Transform::IDENTITY, tune);
    let forward = Velocity::linear(Vec3::NEG_Z * speed);
    app.world_mut().insert(entity, forward);
    entity
}

/// The wide kart rolls for two seconds along a wall at x = 0.85 m: its tyres are 0.16 and
/// 0.18 m deep in the wall and its shell does not touch it. Returns the largest load of a
/// wheel in N, the least height of the normal of its ground and the highest place of the
/// body in m.
fn beside_a_wall(wall: Collider, speed: f32) -> (f32, f32, f32) {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    app.world_mut().spawn((Transform::IDENTITY, wall));
    steps(&mut app, 1);
    let entity = wide_kart(&mut app, speed);
    let (mut load, mut upright, mut height) = (0.0_f32, 1.0_f32, 0.0_f32);
    for _ in 0..120 {
        steps(&mut app, 1);
        for wheel in &state(&app, entity).wheels {
            load = load.max(wheel.load);
            if wheel.ground.is_some() {
                upright = upright.min(wheel.normal.y);
            }
        }
        height = height.max(body_position(&app, entity).y);
    }
    (load, upright, height)
}

#[test]
fn req_phys_042_a_wall_of_triangles_beside_a_wheel_is_not_its_ground() {
    // The same wall as one box.
    let hull =
        Collider::cuboid(1.0, 1.0, 20.0).with_local_pose(Vec3::new(1.85, 1.0, -10.0), Vec3::ZERO);
    for speed in [0.0, 3.0, 10.0] {
        for (name, wall) in [("a box", hull.clone()), ("triangles", wall_of_triangles())] {
            let (load, upright, height) = beside_a_wall(wall, speed);
            let told = format!("{name} at {speed} m/s: {load} N, normal {upright}, {height} m");
            assert!(load < 1.5 * REST_LOAD, "{told}");
            assert!(upright > 0.9999, "{told}");
            assert!(height < 2.0e-3, "{told}");
        }
    }
}

#[test]
fn req_phys_042_ground_that_moves_is_pushed_back() {
    let mut app = app();
    // A plate of 1000 kg that does not fall by itself, and cannot turn.
    let plate = app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.25, 0.0),
        RigidBodyType::Dynamic,
        Collider::cuboid(3.0, 0.25, 3.0),
        BodyMass::new(1000.0, Vec3::splat(1000.0)),
        GravityScale(0.0),
        LockedAxes::rotation_locked(),
    ));
    let entity = kart(&mut app, Vec3::ZERO);

    steps(&mut app, 60);

    // The weight of the kart is all that pushes the two: after a second they have what
    // it gave them.
    let down = MASS * body(&app, entity).linvel().y + 1000.0 * body(&app, plate).linvel().y;
    assert!((down + MASS * G).abs() < 0.005 * MASS * G, "{down} N·s");
    let together = -body(&app, plate).linvel().y;
    let wanted = MASS * G / (MASS + 1000.0);
    assert!((together - wanted).abs() < 0.03 * wanted, "{together} m/s");
}

/// Where a kart is after ten seconds of the same drive, as the bits of its numbers.
fn bits_after_a_drive() -> [u32; 7] {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let entity = kart(&mut app, Vec3::ZERO);
    for step in 0..600_u32 {
        let steer = if step % 200 < 120 { 0.12 } else { -0.3 };
        let front = WheelDrive {
            steer,
            drive: 330.0,
            brake: if step % 150 > 130 { 800.0 } else { 0.0 },
            grip: 1.0,
        };
        let rear = WheelDrive {
            steer: 0.0,
            ..front
        };
        ask(&mut app, entity, front, rear);
        steps(&mut app, 1);
    }
    let pose = body(&app, entity).position();
    let (place, turn) = (pose.translation, pose.rotation);
    [place.x, place.y, place.z, turn.x, turn.y, turn.z, turn.w].map(f32::to_bits)
}

#[test]
fn req_phys_042_the_same_drive_gives_the_same_path_bit_for_bit() {
    assert_eq!(bits_after_a_drive(), bits_after_a_drive());
}
