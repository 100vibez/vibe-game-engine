//! Gravity scale, damping, locked axes and CCD act on a body in the plane (REQ-PHYS-007,
//! criterion 4: criteria 1 to 6 and 8 to 10 of REQ-PHYS-008).

use glam::Vec2;
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};

use super::{app, app_without_gravity, body, body_position, physics, steps};
use crate::{
    Ccd, Collider, Damping, ExternalImpulse, GravityScale, LockedAxes, RigidBodyType, Velocity,
};

fn speed(app: &App, entity: Entity) -> Vec2 {
    body(app, entity).linvel()
}

fn spin(app: &App, entity: Entity) -> f32 {
    body(app, entity).angvel()
}

/// A dynamic disc, far from every other one.
fn disc(app: &mut App, x: f32) -> Entity {
    app.world_mut().spawn((
        Transform::from_xyz(x, 0.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::circle(0.5),
    ))
}

#[test]
fn req_phys_007_gravity_scale_multiplies_gravity() {
    let mut app = app();
    let plain = disc(&mut app, 0.0);
    let none = disc(&mut app, 10.0);
    let double = disc(&mut app, 20.0);
    app.world_mut().insert(none, GravityScale(0.0));
    app.world_mut().insert(double, GravityScale(2.0));

    steps(&mut app, 60);

    let fall = speed(&app, plain).y;
    assert!(fall < -9.0);
    assert_eq!(speed(&app, none).y, 0.0);
    assert!((speed(&app, double).y / fall - 2.0).abs() < 0.01);
}

#[test]
fn req_phys_007_damping_slows_a_body_and_a_spin() {
    let mut app = app_without_gravity();
    let plain = disc(&mut app, 0.0);
    let slowed = disc(&mut app, 10.0);
    let unspun = disc(&mut app, 20.0);
    let moving = Velocity::new(Vec2::new(10.0, 0.0), 8.0);
    app.world_mut().insert(plain, moving.clone());
    let linear = (moving.clone(), Damping::new(1.0, 0.0));
    app.world_mut().insert(slowed, linear);
    app.world_mut()
        .insert(unspun, (moving, Damping::new(0.0, 1.0)));

    steps(&mut app, 60);

    assert!((speed(&app, plain).x - 10.0).abs() < 0.1);
    assert!((spin(&app, plain) - 8.0).abs() < 0.1);
    let speed_left = speed(&app, slowed).x;
    assert!(speed_left < 5.0 && speed_left > 1.0, "{speed_left} m/s");
    let spin_left = spin(&app, unspun);
    assert!(spin_left < 4.0 && spin_left > 1.0, "{spin_left} rad/s");
}

#[test]
fn req_phys_007_a_locked_translation_keeps_the_body_on_that_axis() {
    let mut app = app();
    let entity = disc(&mut app, 0.0);
    let locked = LockedAxes {
        translation_y: true,
        ..Default::default()
    };
    let sideways = Velocity::linear(Vec2::new(1.0, 0.0));
    app.world_mut().insert(entity, (locked, sideways));

    steps(&mut app, 60);

    let at = body_position(&app, entity);
    assert_eq!(at.y, 0.0);
    // The axis that is not locked is free.
    assert!((at.x - 1.0).abs() < 0.05, "{at}");
}

#[test]
fn req_phys_007_a_locked_rotation_takes_no_torque() {
    let mut app = app_without_gravity();
    let free = disc(&mut app, 0.0);
    let locked = disc(&mut app, 10.0);
    app.world_mut()
        .insert(locked, LockedAxes::rotation_locked());
    let push = ExternalImpulse::new(Vec2::ZERO, 1.0);
    app.world_mut().insert(free, push.clone());
    app.world_mut().insert(locked, push);

    steps(&mut app, 1);

    assert!(spin(&app, free) > 0.1);
    assert_eq!(spin(&app, locked), 0.0);
}

#[test]
fn req_phys_007_ccd_is_on_only_with_the_component_that_enables_it() {
    let mut app = app_without_gravity();
    let without = disc(&mut app, 0.0);
    let disabled = disc(&mut app, 10.0);
    let enabled = disc(&mut app, 20.0);
    app.world_mut().insert(disabled, Ccd::Disabled);
    app.world_mut().insert(enabled, Ccd::Enabled);

    steps(&mut app, 1);

    assert!(!body(&app, without).is_ccd_enabled());
    assert!(!body(&app, disabled).is_ccd_enabled());
    assert!(body(&app, enabled).is_ccd_enabled());
}

#[test]
fn req_phys_007_a_component_added_or_changed_later_counts_from_the_next_step() {
    let mut app = app();
    let entity = disc(&mut app, 0.0);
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
    assert!(body.is_rotation_locked());
    // With every axis locked it stays where it is.
    let held_at = body_position(&app, entity);
    steps(&mut app, 10);
    assert_eq!(body_position(&app, entity), held_at);
}

#[test]
fn req_phys_007_a_removed_component_gives_the_default_back() {
    let mut app = app();
    let entity = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        Collider::circle(0.5),
        GravityScale(0.0),
        Damping::new(2.0, 3.0),
        LockedAxes::all(),
        Ccd::Enabled,
    ));
    steps(&mut app, 10);
    assert_eq!(body_position(&app, entity), Vec2::ZERO);

    app.world_mut()
        .remove::<(GravityScale, Damping, LockedAxes, Ccd)>(entity);
    steps(&mut app, 60);

    let body = body(&app, entity);
    assert_eq!(body.gravity_scale(), 1.0);
    assert_eq!((body.linear_damping(), body.angular_damping()), (0.0, 0.0));
    assert!(!body.is_ccd_enabled());
    assert!(!body.is_translation_locked());
    assert!(!body.is_rotation_locked());
    assert!((speed(&app, entity).y + 9.81).abs() < 0.1);
}

#[test]
fn req_phys_007_a_body_made_after_the_components_has_them() {
    let mut app = app();
    let entity = app.world_mut().spawn((
        Transform::default(),
        GravityScale(0.0),
        Damping::new(2.0, 3.0),
        LockedAxes::rotation_locked(),
        Ccd::Enabled,
    ));
    // Criterion 10 of REQ-PHYS-008: without a body the components do nothing.
    steps(&mut app, 3);
    assert_eq!(physics(&app).body_handle(entity), None);

    app.world_mut().insert(entity, RigidBodyType::Dynamic);
    steps(&mut app, 30);

    let body = body(&app, entity);
    assert_eq!(body.gravity_scale(), 0.0);
    assert_eq!((body.linear_damping(), body.angular_damping()), (2.0, 3.0));
    assert!(body.is_rotation_locked());
    assert!(body.is_ccd_enabled());
    assert_eq!(body_position(&app, entity), Vec2::ZERO);
}
