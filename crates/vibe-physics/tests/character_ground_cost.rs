//! What the ground under a character costs in a step (REQ-PHYS-022, criterion 4; issue
//! #1405). A measurement: it prints times and checks nothing, so it is ignored. Run it with
//! `cargo test -p vibe-physics --test character_ground_cost -- --ignored --nocapture`.
//!
//! The times change with the load of the computer by more than some of the differences
//! they are meant to show. What does not change is counted by a test beside the measure:
//! `req_phys_022_on_a_dense_mesh_few_of_the_near_triangles_are_searched`.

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

/// How much a ground rises for each metre along X.
const SLOPE_OF_20: f32 = 0.363_970_23;

/// A floor of 100 × 100 m as a mesh of squares of `size` metres, two triangles each, that
/// rises by `slope` for each metre along X.
fn mesh(app: &mut App, size: f32, slope: f32) {
    let count = (100.0 / size).round() as u32;
    let corner = |index: u32| index as f32 * size - 50.0;
    let mut vertices = Vec::new();
    for z in 0..=count {
        let at = |x: u32| Vec3::new(corner(x), corner(x) * slope, corner(z));
        vertices.extend((0..=count).map(at));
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
    mesh(app, 1.0, 0.0);
}

fn mesh_of_ten_centimetres(app: &mut App) {
    mesh(app, 0.1, 0.0);
}

fn slope_of_ten_centimetres(app: &mut App) {
    mesh(app, 0.1, SLOPE_OF_20);
}

fn slope_of_five_metres(app: &mut App) {
    mesh(app, 5.0, SLOPE_OF_20);
}

/// A ground, how much it rises for each metre along X, and the shape of the characters.
struct Scene {
    make: fn(&mut App),
    slope: f32,
    shape: fn() -> Collider,
}

/// The median time of a step of `SIDE` × `SIDE` characters on a ground, five times: each of
/// 40 steps, after 30 steps to settle. They stand, or walk along X at 1.4 m/s.
fn times(scene: &Scene, walking: bool) -> Vec<Duration> {
    let mut app = new_app();
    (scene.make)(&mut app);
    for index in 0..SIDE * SIDE {
        let (x, z) = ((index % SIDE) as f32, (index / SIDE) as f32);
        let x = 2.0 * x - 31.3;
        // On the slope they start a little over it and come down while they settle.
        let over = if scene.slope == 0.0 { 0.0 } else { 0.1 };
        let height = x * scene.slope + character::STANDING + over;
        let walker = app.world_mut().spawn((
            Transform::from_position(Vec3::new(x, height, 2.0 * z - 31.3)),
            RigidBodyType::KinematicPositionBased,
            (scene.shape)(),
            CharacterController::default(),
            CharacterMotion::default(),
        ));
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

fn capsule() -> Collider {
    Collider::capsule(character::HALF_HEIGHT, character::RADIUS)
}

/// A box as high and as wide as the capsule: its bottom is flat.
fn cuboid() -> Collider {
    Collider::cuboid(character::RADIUS, 0.9, character::RADIUS)
}

#[test]
#[ignore = "a measurement: it prints times and checks nothing"]
fn measure_req_phys_022_the_cost_of_the_ground_under_a_character() {
    let grounds: [(&str, fn(&mut App), f32); 5] = [
        ("one box", floor_of_one_box, 0.0),
        ("a mesh of squares of 1 m", mesh_of_one_metre, 0.0),
        ("a mesh of squares of 10 cm", mesh_of_ten_centimetres, 0.0),
        (
            "a slope of 20 degrees of squares of 10 cm",
            slope_of_ten_centimetres,
            SLOPE_OF_20,
        ),
        (
            "a slope of 20 degrees of squares of 5 m",
            slope_of_five_metres,
            SLOPE_OF_20,
        ),
    ];
    let shapes: [(&str, fn() -> Collider); 2] = [("capsules", capsule), ("boxes", cuboid)];
    let count = SIDE * SIDE;
    for (name, make, slope) in grounds {
        for (shape_name, shape) in shapes {
            let scene = Scene { make, slope, shape };
            let standing = times(&scene, false);
            println!("{count} {shape_name} standing on {name}: {standing:?} a step");
            let walking = times(&scene, true);
            println!("{count} {shape_name} walking on {name}: {walking:?} a step");
        }
    }
}
