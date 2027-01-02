//! A kart of 190 kg on four wheels, and the ground that the tests of the vehicle drive on.
#![allow(dead_code)]

use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// The mass of the kart, in kg.
pub const MASS: f32 = 190.0;
/// What a wheel carries when the kart stands, in N.
pub const REST_LOAD: f32 = 466.0;
/// The grip of its tyres on the road.
pub const GRIP: f32 = 1.55;
/// Gravity, in m/s².
pub const G: f32 = 9.81;

/// One wheel of the kart: 0.3 m, on a spring of 12 kN/m with 65 mm up and 35 mm down, and a
/// second spring of 60 kN/m over the last 15 mm.
pub fn wheel(x: f32, z: f32) -> Wheel {
    Wheel {
        centre: Vec3::new(x, 0.3, z),
        radius: 0.3,
        rest_load: REST_LOAD,
        spring: 12_000.0,
        damper: 850.0,
        droop: 0.035,
        bump: 0.065,
        second_spring: 60_000.0,
        second_from: 0.05,
        peak_slip: 0.0,
    }
}

/// The tune of the kart. Its wheels: front left, front right, rear left, rear right. The
/// origin of the body is on the road when the kart stands.
pub fn tune() -> Vehicle {
    Vehicle {
        wheels: vec![
            wheel(-0.61, -0.6),
            wheel(0.61, -0.6),
            wheel(-0.63, 0.6),
            wheel(0.63, 0.6),
        ],
        grip: vec![GRIP, 0.8],
        ..Vehicle::default()
    }
}

/// The mass of the kart: its centre is 0.27 m over the road.
pub fn mass() -> BodyMass {
    BodyMass::new(MASS, Vec3::new(90.0, 99.0, 72.0)).with_centre(Vec3::new(0.0, 0.27, 0.0))
}

/// The shell of the kart: a box whose floor is 0.15 m over the road.
pub fn shell() -> Collider {
    Collider::cuboid(0.8, 0.5, 0.96).with_local_pose(Vec3::new(0.0, 0.65, 0.0), Vec3::ZERO)
}

/// A kart at a place, with a tune.
pub fn kart_with(app: &mut App, at: Transform, tune: Vehicle) -> Entity {
    app.world_mut()
        .spawn((at, RigidBodyType::Dynamic, shell(), mass(), tune))
}

/// A kart that stands at a place on the road.
pub fn kart(app: &mut App, at: Vec3) -> Entity {
    kart_with(app, Transform::from_position(at), tune())
}

/// A kart that moves forward at a speed, in m/s.
pub fn kart_at_speed(app: &mut App, at: Vec3, speed: f32) -> Entity {
    let entity = kart(app, at);
    let forward = Velocity::linear(Vec3::NEG_Z * speed);
    app.world_mut().insert(entity, forward);
    entity
}

/// A flat road of 400 m by 400 m around a place, whose top is at the height of the place.
pub fn road(app: &mut App, at: Vec3) -> Entity {
    tilted_road(app, at, Quat::IDENTITY)
}

/// A road that is turned about the place.
///
/// It is there one step before what is made after it: a cast finds a collider from the
/// step after the one in which it was made.
pub fn tilted_road(app: &mut App, at: Vec3, rotation: Quat) -> Entity {
    let centre = at + rotation * Vec3::new(0.0, -0.5, 0.0);
    let pose = Transform::from_position(centre).with_rotation(rotation);
    let road = app
        .world_mut()
        .spawn((pose, Collider::cuboid(200.0, 0.5, 200.0)));
    crate::common::steps(app, 1);
    road
}

/// Asks the same of every wheel.
pub fn ask_all(app: &mut App, entity: Entity, wheel: WheelDrive) {
    let wheels = vec![wheel; 4];
    app.world_mut().insert(entity, VehicleDrive { wheels });
}

/// Asks the front wheels one thing and the rear wheels another.
pub fn ask(app: &mut App, entity: Entity, front: WheelDrive, rear: WheelDrive) {
    let wheels = vec![front, front, rear, rear];
    app.world_mut().insert(entity, VehicleDrive { wheels });
}

/// What the wheels did in the last step: as many as the vehicle was given, so that a test that
/// looks at each of them cannot pass without having looked at one.
pub fn state(app: &App, entity: Entity) -> &VehicleState {
    let state = app.world().get::<VehicleState>(entity);
    let state = state.expect("the vehicle has a state");
    let given = app.world().get::<Vehicle>(entity).expect("a vehicle");
    assert!(!given.wheels.is_empty(), "a vehicle without wheels");
    assert_eq!(state.wheels.len(), given.wheels.len(), "wheels seen");
    state
}
