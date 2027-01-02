//! What a cast that begins in contact with a mesh costs, and a step with a car that stands on
//! one (REQ-PHYS-018, Notes). A measurement: it prints times and checks nothing, so it is ignored.
//! Run it with
//! `cargo test --release -p vibe-physics --test mesh_start_cost -- --ignored --nocapture`.

mod common;
mod kart;

use std::hint::black_box;
use std::time::Instant;

use common::{app as new_app, physics, steps};
use glam::{Quat, Vec3};
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// Half a side of the level mesh, in metres.
const HALF: f32 = 10.0;

/// A level mesh of 20 × 20 m with squares of `size` metres, two triangles each.
fn mesh(app: &mut App, size: f32) {
    let count = (2.0 * HALF / size).round() as u32;
    let corner = |index: u32| index as f32 * size - HALF;
    let row = |z: u32| (0..=count).map(move |x| Vec3::new(corner(x), 0.0, corner(z)));
    let vertices = (0..=count).flat_map(row).collect();
    let squares = (0..count * count).map(|n| n / count * (count + 1) + n % count);
    let indices = squares.flat_map(|first| {
        let (next, below) = (first + 1, first + count + 1);
        [[first, below, next], [next, below, below + 1]]
    });
    let shape = ColliderShape::TriMesh {
        vertices,
        indices: indices.collect(),
    };
    app.world_mut().spawn((
        Transform::IDENTITY,
        RigidBodyType::Static,
        Collider::new(shape),
    ));
}

/// The time of one cast of `shape` down 0.1 m from `height`, in nanoseconds: the median of 15
/// rounds of 4,000 casts, and the shortest and the longest.
fn of_a_cast(app: &App, shape: &ColliderShape, height: f32) -> [f64; 3] {
    let filter = QueryFilter::new();
    let world = physics(app);
    let mut rounds: Vec<f64> = (0..15)
        .map(|_| {
            let start = Instant::now();
            for cast in 0..4_000_u16 {
                // Places that lie on no line of the mesh.
                let along = f32::from(cast % 64);
                let from = Vec3::new(along * 0.0713 - 2.3, height, along * 0.0391 - 1.1);
                let hit = world.shape_cast(shape, from, Quat::IDENTITY, Vec3::NEG_Y, 0.1, &filter);
                black_box(hit.expect("ground under the shape"));
            }
            start.elapsed().as_secs_f64() * 1e9 / 4_000.0
        })
        .collect();
    rounds.sort_by(f64::total_cmp);
    [rounds[7], rounds[0], rounds[14]]
}

/// The time of a step with a car that stands on the mesh, in the same three numbers.
fn of_a_step(app: &mut App) -> [f64; 3] {
    kart::kart(app, Vec3::new(0.03, 0.0, 0.04));
    steps(app, 240);
    let mut rounds: Vec<f64> = (0..15)
        .map(|_| {
            let start = Instant::now();
            steps(app, 200);
            start.elapsed().as_secs_f64() * 1e9 / 200.0
        })
        .collect();
    rounds.sort_by(f64::total_cmp);
    [rounds[7], rounds[0], rounds[14]]
}

#[test]
#[ignore = "a measurement: it prints times and checks nothing"]
fn measure_req_phys_018_a_cast_that_begins_in_a_mesh() {
    let ball = (ColliderShape::sphere(0.3), 0.3);
    let capsule = (ColliderShape::capsule(0.6, 0.3), 0.9);
    for size in [1.0, 0.25, 0.1_f32] {
        let mut app = new_app();
        mesh(&mut app, size);
        steps(&mut app, 1);
        let near = 2.0 * (0.6 / size + 1.0).powi(2);
        println!("squares of {size} m, some {near:.0} triangles near the shape");
        for (name, (shape, standing)) in [("ball", &ball), ("capsule", &capsule)] {
            let began = of_a_cast(&app, shape, standing - 0.05);
            let over = of_a_cast(&app, shape, standing + 0.05);
            println!("cast {size} {name} in-contact {began:.0?}");
            println!("cast {size} {name} from-above {over:.0?}");
        }
        println!("step {size} car standing {:.0?}", of_a_step(&mut app));
    }
}
