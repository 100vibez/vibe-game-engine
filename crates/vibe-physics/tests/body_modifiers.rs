//! Gravity scale, damping, locked axes and CCD are applied to the body (REQ-PHYS-008).
#![cfg(feature = "3d")]

mod common;

use common::*;
use glam::Vec3;
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

fn speed(app: &App, entity: Entity) -> Vec3 {
    body(app, entity).linvel()
}

fn spin(app: &App, entity: Entity) -> Vec3 {
    body(app, entity).angvel()
}

/// A dynamic ball, far from every other one.
fn ball(app: &mut App, x: f32) -> Entity {
    app.world_mut().spawn((
        Transform::from_xyz(x, 0.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ))
}

#[test]
fn req_phys_008_gravity_scale_multiplies_gravity() {
    let mut app = app();
    let plain = ball(&mut app, 0.0);
    let none = ball(&mut app, 10.0);
    let double = ball(&mut app, 20.0);
    app.world_mut().insert(none, GravityScale(0.0));
    app.world_mut().insert(double, GravityScale(2.0));

    steps(&mut app, 60);

    let fall = speed(&app, plain).y;
    assert!(fall < -9.0);
    assert_eq!(speed(&app, none).y, 0.0);
    assert!((speed(&app, double).y / fall - 2.0).abs() < 0.01);
}

#[test]
fn req_phys_008_linear_damping_slows_a_body() {
    let mut app = app_without_gravity();
    let plain = ball(&mut app, 0.0);
    let damped = ball(&mut app, 10.0);
    let fast = Velocity::linear(Vec3::new(0.0, 0.0, 10.0));
    app.world_mut().insert(plain, fast.clone());
    app.world_mut()
        .insert(damped, (fast, Damping::new(1.0, 0.0)));

    steps(&mut app, 60);

    assert!((speed(&app, plain).z - 10.0).abs() < 0.1);
    let slowed = speed(&app, damped).z;
    assert!(slowed < 5.0 && slowed > 1.0, "{slowed} m/s");
}

#[test]
fn req_phys_008_angular_damping_slows_a_spin() {
    let mut app = app_without_gravity();
    let plain = ball(&mut app, 0.0);
    let damped = ball(&mut app, 10.0);
    let turning = Velocity::new(Vec3::ZERO, Vec3::new(0.0, 8.0, 0.0));
    app.world_mut().insert(plain, turning.clone());
    app.world_mut()
        .insert(damped, (turning, Damping::new(0.0, 1.0)));

    steps(&mut app, 60);

    assert!((spin(&app, plain).y - 8.0).abs() < 0.1);
    let slowed = spin(&app, damped).y;
    assert!(slowed < 4.0 && slowed > 1.0, "{slowed} rad/s");
}

#[test]
fn req_phys_008_a_locked_translation_keeps_the_body_on_that_axis() {
    let mut app = app();
    let entity = ball(&mut app, 0.0);
    let locked = LockedAxes {
        translation_y: true,
        ..Default::default()
    };
    app.world_mut()
        .insert(entity, (locked, Velocity::linear(Vec3::new(1.0, 0.0, 0.0))));

    steps(&mut app, 60);

    let at = body_position(&app, entity);
    assert_eq!(at.y, 0.0);
    // The axes that are not locked are free.
    assert!((at.x - 1.0).abs() < 0.05, "{at}");
}

#[test]
fn req_phys_008_locked_rotations_take_no_torque() {
    let mut app = app_without_gravity();
    let free = ball(&mut app, 0.0);
    let locked = ball(&mut app, 10.0);
    app.world_mut()
        .insert(locked, LockedAxes::rotation_locked());
    let push = ExternalImpulse::new(Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0));
    app.world_mut().insert(free, push.clone());
    app.world_mut().insert(locked, push);

    steps(&mut app, 1);

    assert!(spin(&app, free).y > 0.1);
    assert_eq!(spin(&app, locked), Vec3::ZERO);
}

#[test]
fn req_phys_008_ccd_is_on_only_with_the_component_that_enables_it() {
    let mut app = app_without_gravity();
    let without = ball(&mut app, 0.0);
    let disabled = ball(&mut app, 10.0);
    let enabled = ball(&mut app, 20.0);
    app.world_mut().insert(disabled, Ccd::Disabled);
    app.world_mut().insert(enabled, Ccd::Enabled);

    steps(&mut app, 1);

    assert!(!body(&app, without).is_ccd_enabled());
    assert!(!body(&app, disabled).is_ccd_enabled());
    assert!(body(&app, enabled).is_ccd_enabled());
}

#[test]
fn req_phys_008_a_fast_body_with_ccd_does_not_pass_a_thin_wall() {
    fn end_of_flight(wall: bool) -> f32 {
        let mut app = app_without_gravity();
        let world = app.world_mut();
        // A wall 0.1 m thick at x = 5.
        if wall {
            world.spawn((
                Transform::from_xyz(5.0, 0.0, 0.0),
                RigidBodyType::Static,
                Collider::cuboid(0.05, 5.0, 5.0),
            ));
        }
        let bullet = world.spawn((
            Transform::default(),
            RigidBodyType::Dynamic,
            Collider::sphere(0.1),
            Velocity::linear(Vec3::new(100.0, 0.0, 0.0)),
            Ccd::Enabled,
        ));
        // It moves 1.67 m in a step and reaches the wall in the third.
        steps(&mut app, 6);
        body_position(&app, bullet).x
    }

    let at_the_wall = end_of_flight(true);
    assert!(
        at_the_wall < 5.0,
        "the body with CCD is at x = {at_the_wall}"
    );
    // Without the wall the same body is far past x = 5, so it is the wall that stops it.
    // The library stops a fast body at a fixed collider also without CCD (rapier 0.35), so
    // the same flight without CCD is no test of the component.
    let without_wall = end_of_flight(false);
    assert!(
        without_wall > 9.0,
        "the body without a wall is at x = {without_wall}"
    );
}

#[test]
fn req_phys_008_a_component_added_or_changed_later_counts_from_the_next_step() {
    let mut app = app();
    let entity = ball(&mut app, 0.0);
    steps(&mut app, 30);
    let falling = speed(&app, entity).y;
    assert!(falling < -4.0);

    // Added later: with a gravity scale of zero the speed stays what it is.
    app.world_mut().insert(entity, GravityScale(0.0));
    steps(&mut app, 30);
    assert_eq!(speed(&app, entity).y, falling);

    // Changed later: gravity pulls upwards.
    app.world_mut().insert(entity, GravityScale(-1.0));
    steps(&mut app, 1);
    assert!(speed(&app, entity).y > falling);

    // The other three, added later.
    app.world_mut()
        .insert(entity, (Damping::new(0.5, 0.25), Ccd::Enabled));
    app.world_mut().insert(entity, LockedAxes::all());
    steps(&mut app, 1);
    let body = body(&app, entity);
    assert_eq!((body.linear_damping(), body.angular_damping()), (0.5, 0.25));
    assert!(body.is_ccd_enabled());
    assert!(body.is_translation_locked());
    assert_eq!(body.is_rotation_locked(), [true; 3]);
    // With every axis locked it stays where it is.
    let held_at = body_position(&app, entity);
    steps(&mut app, 10);
    assert_eq!(body_position(&app, entity), held_at);
}

#[test]
fn req_phys_008_a_removed_component_gives_the_default_back() {
    let mut app = app();
    let entity = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
        GravityScale(0.0),
        Damping::new(2.0, 3.0),
        LockedAxes::all(),
        Ccd::Enabled,
    ));
    steps(&mut app, 10);
    assert_eq!(body_position(&app, entity), Vec3::ZERO);

    app.world_mut()
        .remove::<(GravityScale, Damping, LockedAxes, Ccd)>(entity);
    steps(&mut app, 60);

    let body = body(&app, entity);
    assert_eq!(body.gravity_scale(), 1.0);
    assert_eq!((body.linear_damping(), body.angular_damping()), (0.0, 0.0));
    assert!(!body.is_ccd_enabled());
    assert!(!body.is_translation_locked());
    assert_eq!(body.is_rotation_locked(), [false; 3]);
    assert!((speed(&app, entity).y + 9.81).abs() < 0.1);
}

#[test]
fn req_phys_008_a_body_made_after_the_components_has_them() {
    let mut app = app();
    let entity = app.world_mut().spawn((
        Transform::default(),
        GravityScale(0.0),
        Damping::new(2.0, 3.0),
        Ccd::Enabled,
    ));
    // Criterion 10: without a body the components do nothing.
    steps(&mut app, 3);
    assert_eq!(physics(&app).body_handle(entity), None);

    app.world_mut().insert(entity, RigidBodyType::Dynamic);
    steps(&mut app, 30);

    let body = body(&app, entity);
    assert_eq!(body.gravity_scale(), 0.0);
    assert_eq!((body.linear_damping(), body.angular_damping()), (2.0, 3.0));
    assert!(body.is_ccd_enabled());
    assert_eq!(body_position(&app, entity), Vec3::ZERO);
}
