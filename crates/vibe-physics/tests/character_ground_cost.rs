//! What the ground under a character costs in a step (REQ-PHYS-022, criterion 4; issue
//! #1405). A measurement: it prints times and checks nothing, so it is ignored. Run it with
//! `cargo test -p vibe-physics --test character_ground_cost -- --ignored --nocapture`.

mod character;
mod common;

use std::time::{Duration, Instant};

use common::{app as new_app, steps};
use glam::Vec3;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// The characters stand in a square of this many on a side, 2 m apart.
const SIDE: usize = 32;

/// A floor of one box of 100 × 100 m.
fn floor_of_one_box(app: &mut App) {
    character::block(app, Vec3::new(0.0, -0.5, 0.0), Vec3::new(50.0, 0.5, 50.0));
}

/// A floor of 100 × 100 m as a mesh of squares of `size` metres, two triangles each.
fn mesh(app: &mut App, size: f32) {
    let count = (100.0 / size).round() as u32;
    let corner = |index: u32| index as f32 * size - 50.0;
    let mut vertices = Vec::new();
    for z in 0..=count {
        vertices.extend((0..=count).map(|x| Vec3::new(corner(x), 0.0, corner(z))));
    }
    let mut indices = Vec::new();
    for z in 0..count {
        for x in 0..count {
            let first = z * (count + 1) + x;
            let (next, below) = (first + 1, first + count + 1);
            indices.extend([[first, below, next], [next, below, below + 1]]);
        }
    }
    let shape = ColliderShape::TriMesh { vertices, indices };
    app.world_mut().spawn((
        Transform::IDENTITY,
        RigidBodyType::Static,
        Collider::new(shape),
    ));
}

fn mesh_of_one_metre(app: &mut App) {
    mesh(app, 1.0);
}

fn mesh_of_ten_centimetres(app: &mut App) {
    mesh(app, 0.1);
}

/// The median time of a step of `SIDE` × `SIDE` characters on a ground, five times: each of
/// 40 steps, after 30 steps to settle. They stand, or walk along X at 1.4 m/s.
fn times(make: fn(&mut App), walking: bool) -> Vec<Duration> {
    let mut app = new_app();
    make(&mut app);
    for index in 0..SIDE * SIDE {
        let (x, z) = ((index % SIDE) as f32, (index / SIDE) as f32);
        let at = Vec3::new(2.0 * x - 31.3, character::STANDING, 2.0 * z - 31.3);
        let walker = character::character(&mut app, at);
        if walking {
            character::walk(&mut app, walker, Vec3::X * 1.4);
        }
    }
    steps(&mut app, 30);
    let median = |app: &mut App| {
        let mut found: Vec<Duration> = (0..40)
            .map(|_| {
                let start = Instant::now();
                steps(app, 1);
                start.elapsed()
            })
            .collect();
        found.sort_unstable();
        found[found.len() / 2]
    };
    (0..5).map(|_| median(&mut app)).collect()
}

#[test]
#[ignore = "a measurement: it prints times and checks nothing"]
fn measure_req_phys_022_the_cost_of_the_ground_under_a_character() {
    let grounds: [(&str, fn(&mut App)); 3] = [
        ("one box", floor_of_one_box),
        ("a mesh of squares of 1 m", mesh_of_one_metre),
        ("a mesh of squares of 10 cm", mesh_of_ten_centimetres),
    ];
    for (name, make) in grounds {
        for walking in [false, true] {
            let found = times(make, walking);
            let what = if walking { "walking" } else { "standing" };
            println!(
                "{} characters {what} on {name}: {found:?} a step",
                SIDE * SIDE
            );
        }
    }
}
