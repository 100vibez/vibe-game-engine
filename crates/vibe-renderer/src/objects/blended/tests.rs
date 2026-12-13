//! Tests of the order of blended things, which need no GPU.

use std::f32::consts::FRAC_PI_2;

use glam::Quat;
use vibe_core::World;

use super::*;

/// The view matrix of a camera at a place.
fn view(position: Vec3, rotation: Quat) -> Mat4 {
    Mat4::from_rotation_translation(rotation, position).inverse()
}

/// Entities in the order in which they were spawned.
fn entities<const N: usize>() -> [Entity; N] {
    let mut world = World::new();
    std::array::from_fn(|_| world.spawn_empty())
}

/// The places in `things` in the order in which a camera draws them.
fn drawn(view: &Mat4, things: &[(Vec3, Entity)]) -> Vec<usize> {
    let order = BlendOrder::of(view);
    let key = |index: &usize| (order.depth(things[*index].0), things[*index].1);
    let mut drawn: Vec<usize> = (0..things.len()).collect();
    drawn.sort_by(|a, b| BlendOrder::compare(key(a), key(b)));
    drawn
}

// REQ-RND-040, criterion 1
#[test]
fn req_rnd_040_the_order_is_the_depth_and_not_the_distance() {
    let [near, far] = entities();
    let camera = view(Vec3::new(0.0, 0.0, 10.0), Quat::IDENTITY);
    // The near one is far to the side, so that it is at a greater distance from the camera.
    let things = [(Vec3::new(30.0, 0.0, 1.0), near), (Vec3::ZERO, far)];
    assert_eq!(drawn(&camera, &things), [1, 0]);

    let turned = view(Vec3::new(10.0, 0.0, 0.0), Quat::from_rotation_y(FRAC_PI_2));
    let things = [(Vec3::new(1.0, 0.0, 30.0), near), (Vec3::ZERO, far)];
    assert_eq!(drawn(&turned, &things), [1, 0]);
}

// REQ-RND-040, criterion 3
#[test]
fn req_rnd_040_things_at_the_same_depth_are_in_the_order_of_their_entities() {
    let [a, b, c, d] = entities();
    // Every sign of x and y, at a depth of 0 and at another one.
    for z in [0.0, -0.0, 2.3] {
        let place = |x: f32, y: f32| Vec3::new(x, y, z);
        let things = [
            (place(-3.0, -5.0), c),
            (place(7.1, 0.3), a),
            (place(-0.2, 4.0), d),
            (place(0.0, -9.0), b),
        ];
        let camera = view(Vec3::new(0.0, 0.0, 10.0), Quat::IDENTITY);
        assert_eq!(drawn(&camera, &things), [1, 3, 0, 2], "at {z}");
    }
}

// REQ-RND-040, criterion 3
#[test]
fn req_rnd_040_a_turned_camera_that_moves_keeps_the_order_of_equal_depths() {
    let [a, b, c] = entities();
    let place = |x: f32, z: f32| Vec3::new(x, 0.7, z);
    let things = [
        (place(-30.0, 12.0), b),
        (place(25.0, -17.0), c),
        (place(0.1, 40.0), a),
    ];
    // It looks straight down.
    let down = Quat::from_rotation_x(-FRAC_PI_2);
    for step in 0..100 {
        let step = step as f32;
        let camera = view(Vec3::new(step * 0.37, 20.0 + step * 0.01, step), down);
        assert_eq!(drawn(&camera, &things), [2, 0, 1], "at step {step}");
    }
}
