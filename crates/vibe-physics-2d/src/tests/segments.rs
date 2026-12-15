//! A collider of several segments (REQ-PHYS-029, criterion 7). One without segments is in
//! `invalid_shapes.rs`, which reads the warnings.

use glam::Vec2;
use vibe_core::Transform;

use super::{app, steps};
use crate::{Collider, ColliderShape, RigidBodyType};

/// Two segments apart: a floor from 0 to 2 at y = 0, and one from 3 to 5.
fn two_floors() -> Collider {
    let segments = vec![
        [Vec2::new(0.0, 0.0), Vec2::new(2.0, 0.0)],
        [Vec2::new(3.0, 0.0), Vec2::new(5.0, 0.0)],
    ];
    Collider::new(ColliderShape::Segments { segments })
}

#[test]
fn req_phys_029_bodies_land_on_each_segment_and_fall_between_them() {
    let mut app = app();
    let world = app.world_mut();
    world.spawn((Transform::from_xyz(10.0, 1.0, -2.0), two_floors()));
    let balls = [11.0, 12.5, 14.0].map(|x| {
        app.world_mut().spawn((
            Transform::from_xyz(x, 3.0, 0.0),
            RigidBodyType::Dynamic,
            Collider::circle(0.25),
        ))
    });

    steps(&mut app, 90);

    let height = |ball| {
        let place = app.world().get::<Transform>(ball);
        place.expect("the ball is there").position.y
    };
    assert!(
        (height(balls[0]) - 1.25).abs() < 0.01,
        "{}",
        height(balls[0])
    );
    assert!(height(balls[1]) < 0.0, "{}", height(balls[1]));
    assert!(
        (height(balls[2]) - 1.25).abs() < 0.01,
        "{}",
        height(balls[2])
    );
}
