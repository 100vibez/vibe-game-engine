//! A character stands still on ground with far corners that is not level (REQ-PHYS-022,
//! criterion 4; issue #1418).

mod character;
mod common;

use common::{app as new_app, steps};
use glam::{Quat, Vec3};
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// The shapes a character is tried with.
fn shapes() -> [(&'static str, Collider); 4] {
    [
        ("capsule", Collider::capsule(0.6, 0.3)),
        ("ball", Collider::sphere(0.4)),
        ("box", Collider::cuboid(0.3, 0.9, 0.3)),
        ("cylinder", Collider::cylinder(0.9, 0.3)),
    ]
}

/// One triangle of `half` metres that leans by `turn`, with a point of its inside at the
/// origin.
fn triangle(app: &mut App, half: f32, turn: Quat) {
    let corners = [(-1.0, -0.75), (0.0, 1.1), (1.0, -0.75)];
    let corners = corners.map(|(x, z)| turn * (Vec3::new(x, 0.0, z) * half));
    let shape = ColliderShape::TriMesh {
        vertices: corners.to_vec(),
        indices: vec![[0, 1, 2]],
    };
    let ground = (Transform::IDENTITY, RigidBodyType::Static);
    app.world_mut().spawn((ground, Collider::new(shape)));
}

/// A box of `half` metres to each side and a metre thick that leans by `turn`, with the middle
/// of its top at the origin.
fn slab(app: &mut App, half: f32, turn: Quat) {
    let place = Transform::from_position(turn * Vec3::Y * -0.5).with_rotation(turn);
    let ground = (place, RigidBodyType::Static);
    app.world_mut()
        .spawn((ground, Collider::cuboid(half, 0.5, half)));
}

/// How far a character moves in eight steps after it settled, at the most over 40 places.
fn moved(app: &mut App, collider: &Collider, tilt: f32) -> f32 {
    let mut most = 0.0_f32;
    for index in 0..40 {
        let (i, j) = ((index % 8) as f32, (index / 8) as f32);
        let (x, z) = (-0.13 + 0.0337 * i, -0.08 + 0.0371 * j);
        let at = Vec3::new(x, x * tilt.to_radians().tan() + 1.3, z);
        let walker = app.world_mut().spawn((
            Transform::from_position(at),
            RigidBodyType::KinematicPositionBased,
            collider.clone(),
            CharacterController::default(),
            CharacterMotion::default(),
        ));
        steps(app, 60);
        let path = character::track(app, walker, 8);
        app.world_mut().despawn(walker);
        let off = path.iter().map(|place| place.distance(path[0]));
        most = off.fold(most, f32::max);
        assert!(path[0].distance(at) < 1.5, "it stands on the ground");
    }
    most
}

/// Checks that no character moves on a kind of ground, of each size and tilt.
fn stands_still_on(make: fn(&mut App, f32, Quat)) {
    let sizes = [10.0, 40.0, 200.0];
    let grounds = sizes.map(|half| [0.6, 10.0, 30.0].map(|tilt| (half, tilt)));
    let mut moving = Vec::new();
    for (half, tilt) in grounds.into_iter().flatten() {
        let mut app = new_app();
        make(&mut app, half, Quat::from_rotation_z(f32::to_radians(tilt)));
        for (shape, collider) in &shapes() {
            let most = moved(&mut app, collider, tilt) * 1000.0;
            if most > 0.0 {
                moving.push(format!("a {shape} on {half} m at {tilt}°: by {most:.3} mm"));
            }
        }
    }
    assert!(moving.is_empty(), "{moving:#?}");
}

#[test]
fn req_phys_022_a_character_stands_still_on_a_large_triangle_that_is_not_level() {
    stands_still_on(triangle);
}

#[test]
fn req_phys_022_a_character_stands_still_on_a_large_box_that_is_not_level() {
    stands_still_on(slab);
}

// A cast of the library can find the side of a deck that the character only grazes. It was
// taken for ground, and the character went down beside it by its whole reach in one step.
#[test]
fn req_phys_022_a_character_that_grazes_the_side_of_a_deck_falls_past_it() {
    let edge = 1.0 + 0.3 + 0.02;
    let mut app = new_app();
    character::block(&mut app, Vec3::ZERO, Vec3::new(1.0, 0.1, 1.0));
    for index in 0..180 {
        let past = 0.00001 * (index / 3 + 1) as f32;
        let down = [0.03, 0.1, 0.1386][index % 3];
        let stands = Vec3::new(0.0, 0.1 + character::STANDING, 0.0);
        let walker = character::character(&mut app, stands);
        steps(&mut app, 10);
        assert!(character::state(&app, walker).grounded);
        let at = stands + Vec3::new(edge + past, -down, 0.0);
        let place = app.world_mut().get_mut::<Transform>(walker);
        place.expect("a character").position = at;
        steps(&mut app, 1);
        let fell = at.y - character::place(&app, walker).y;
        app.world_mut().despawn(walker);
        assert!(fell < 0.05, "{past} m past the edge it fell {fell} m");
    }
}
