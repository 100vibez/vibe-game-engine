//! The `sensor` field of `Collider` is the one sensor switch (REQ-PHYS-010).
#![cfg(feature = "3d")]

mod common;

use common::*;
use vibe_core::Transform;
use vibe_physics::prelude::*;

/// The height of a ball a second and a half after it started just over a ground.
fn height_over(ground: Collider) -> f32 {
    let mut app = app();
    let world = app.world_mut();
    world.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        ground,
    ));
    let ball = world.spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));
    steps(&mut app, 90);
    body_position(&app, ball).y
}

#[test]
fn req_phys_010_a_body_falls_through_a_collider_that_is_a_sensor() {
    let height = height_over(Collider::cuboid(5.0, 0.5, 5.0).sensor());
    assert!(height < -3.0, "{height}");
}

#[test]
fn req_phys_010_a_body_rests_on_a_collider_that_is_not_a_sensor() {
    let height = height_over(Collider::cuboid(5.0, 0.5, 5.0));
    assert!((height - 0.5).abs() < 0.05, "{height}");
}
