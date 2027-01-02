//! How often a cast that begins in contact asks for the order of distances without rounding, and
//! what such a cast takes (REQ-PHYS-018, Notes). A measurement: it prints and checks nothing.

use std::hint::black_box;
use std::time::Instant;

use super::super::exact::tests::asked;
use super::*;
use crate::rapier::parry::shape::HeightField;
use crate::rapier::parry::utils::Array2;

/// Posts on a side of the ground, and the squares between them, in metres.
const POSTS: usize = 129;
const SIZE: f32 = 0.25;

/// A ground with slopes up to some 20 degrees, or a level one.
fn height(is_level: bool, x: f32, z: f32) -> f32 {
    if is_level {
        return 0.0;
    }
    0.4 * (x * 0.7).sin() + 0.3 * (z * 0.9 + x * 0.2).cos()
}

/// The corner of a square, in metres.
fn at(number: usize) -> f32 {
    (number as f32 - 64.0) * SIZE
}

fn grid(is_level: bool) -> Box<dyn Shape> {
    // One column along Z after the other.
    let heights = (0..POSTS * POSTS).map(|n| height(is_level, at(n / POSTS), at(n % POSTS)));
    let heights = Array2::new(POSTS, POSTS, heights.collect());
    let side = (POSTS - 1) as f32 * SIZE;
    Box::new(HeightField::new(heights, Vec3::new(side, 1.0, side)))
}

/// Squares with two triangles each. On a road they are twenty times as long as they are wide.
fn mesh(is_level: bool, is_road: bool) -> Box<dyn Shape> {
    let wide = if is_road { 0.05 } else { 1.0 };
    let place = |x: usize, z: usize| {
        let (x, z) = (at(x) * wide, at(z));
        Vec3::new(x, height(is_level, x, z), z)
    };
    let corners = (0..POSTS * POSTS).map(|n| place(n % POSTS, n / POSTS));
    let squares = (0..(POSTS - 1) * (POSTS - 1)).map(|n| n / (POSTS - 1) * POSTS + n % (POSTS - 1));
    let faces = squares.flat_map(|first| {
        let [a, b, c] = [first, first + 1, first + POSTS].map(|corner| corner as u32);
        [[a, c, b], [b, c, c + 1]]
    });
    let mesh = TriMesh::new(corners.collect(), faces.collect());
    Box::new(mesh.expect("a mesh"))
}

#[test]
#[ignore = "a measurement: it prints counts and times and checks nothing"]
fn measure_req_phys_018_how_often_the_exact_order_is_asked() {
    let grounds: [(&str, Box<dyn Shape>, bool, f32); 6] = [
        ("level mesh", mesh(true, false), true, 1.0),
        ("mesh with slopes", mesh(false, false), false, 1.0),
        ("level road of strips", mesh(true, true), true, 0.05),
        ("road of strips with slopes", mesh(false, true), false, 0.05),
        ("level grid of heights", grid(true), true, 1.0),
        ("grid of heights with slopes", grid(false), false, 1.0),
    ];
    let shapes: [(&str, Box<dyn Shape>, f32); 2] = [
        ("ball", Box::new(Ball::new(0.3)), 0.25),
        ("capsule", Box::new(Capsule::new_y(0.6, 0.3)), 0.85),
    ];
    for (ground, collider, is_level, wide) in &grounds {
        for (name, shape, over) in &shapes {
            for (foot, beside) in FEET {
                let places = places(beside, (*is_level, *wide, *over));
                let told = measured(&**collider, &**shape, &places);
                println!("{ground}, {name}, {foot}: {told}");
            }
        }
    }
}

/// How far the foot of the shape is beside the corner of a square, as a part of its side.
const FEET: [(&str, [f32; 2]); 3] = [
    ("inside", [0.37, 0.21]),
    ("on a line", [0.0, 0.4]),
    ("on a corner", [0.0; 2]),
];

fn places(beside: [f32; 2], (is_level, wide, over): (bool, f32, f32)) -> Vec<Pose> {
    let place = |n: usize| {
        let x = (at(48 + n % 32) + beside[0] * SIZE) * wide;
        let z = at(48 + n / 32) + beside[1] * SIZE;
        let y = height(is_level, x, z) + over;
        Pose::from_parts(Vec3::new(x, y, z), Quat::IDENTITY)
    };
    (0..1_024).map(place).collect()
}

/// How many casts begin in the ground, how many ask for the exact order, and the time of one: the
/// median of 15 rounds, the shortest and the longest.
fn measured(ground: &dyn Shape, shape: &dyn Shape, places: &[Pose]) -> String {
    let options = ShapeCastOptions::with_max_time_of_impact(0.1);
    let cast = |pose| hit((pose, Vec3::NEG_Y), ground, shape, options);
    asked();
    let met = places.iter().filter_map(cast);
    let met = met.filter(|hit| hit.time_of_impact == 0.0).count();
    let [times, triangles] = asked();
    let mut rounds: Vec<f64> = (0..15)
        .map(|_| {
            let start = Instant::now();
            for pose in places {
                black_box(cast(pose));
            }
            start.elapsed().as_secs_f64() * 1e9 / places.len() as f64
        })
        .collect();
    rounds.sort_by(f64::total_cmp);
    let of = triangles as f64 / times.max(1) as f64;
    let [least, median, most] = [rounds[0], rounds[7], rounds[14]];
    format!("{met} of 1024 begin in it, {times} ask, of {of:.1} triangles; {median:.0} ns ({least:.0} to {most:.0})")
}
