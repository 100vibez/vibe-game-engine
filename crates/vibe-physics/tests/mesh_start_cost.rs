//! What a cast that begins in contact with a mesh costs, and a step with a car that stands on
//! one, asleep and with its wheels at work (REQ-PHYS-018, Notes). A measurement: it prints times and checks nothing, so it is ignored.
//! Run it with
//! `cargo test --release -p vibe-physics --test mesh_start_cost -- --ignored --nocapture`.

mod common;
mod kart;

use std::hint::black_box;
use std::time::Instant;

use common::{app as new_app, body, physics, steps};
use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// Half a side of the level mesh, in metres.
const HALF: f32 = 10.0;

/// Where a line of the mesh lies. The mesh and the places of the casts both take it from here, so
/// that a place on a line is on it to the last bit.
fn line(index: u32, size: f32) -> f32 {
    index as f32 * size - HALF
}

/// A level mesh of 20 × 20 m whose pieces have `size` metres along X and Z, two triangles each.
fn mesh(app: &mut App, size: [f32; 2]) {
    let [wide, deep] = size.map(|size| (2.0 * HALF / size).round() as u32);
    let place = move |x, z| Vec3::new(line(x, size[0]), 0.0, line(z, size[1]));
    let row = |z: u32| (0..=wide).map(move |x| place(x, z));
    let vertices = (0..=deep).flat_map(row).collect();
    let pieces = (0..wide * deep).map(|n| n / wide * (wide + 1) + n % wide);
    let indices = pieces.flat_map(|first| {
        let (next, below) = (first + 1, first + wide + 1);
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

/// How many cycles of the processor a nanosecond has now. Its clock changes by a third and more
/// while this runs, so times alone cannot be held against one another. Each of these
/// steps waits for the one before it, and takes four cycles: three to multiply and one more.
fn clock() -> f64 {
    let start = Instant::now();
    let mut number = black_box(3_u64);
    for step in 0..50_000 {
        number = number.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ step;
    }
    black_box(number);
    200_000.0 / (start.elapsed().as_secs_f64() * 1e9)
}

/// Where the middle of the shape is over the squares of the mesh.
#[derive(Clone, Copy, Debug)]
enum Foot {
    /// On no line.
    Inside,
    /// On the line between two triangles.
    OnALine,
    /// On a corner of six triangles.
    OnACorner,
}

impl Foot {
    /// A place for one of 64 casts on pieces of `size` metres along X and Z.
    fn place(self, cast: u16, size: [f32; 2]) -> [f32; 2] {
        let near = |from: f32, size: f32| ((from + HALF) / size).round() as u32;
        let piece = [
            near(-2.3, size[0]) + u32::from(cast % 8),
            near(-1.1, size[1]),
        ];
        let [x, z] = [0, 1].map(|axis| {
            let [from, to] = [0, 1].map(|next| line(piece[axis] + next, size[axis]));
            move |part: f32| from + part * (to - from)
        });
        let along = f32::from(cast % 64) / 64.0;
        let place = match self {
            // In one of the two triangles and then in the other.
            Self::Inside => {
                let parts = [0.12 + 0.04 * f32::from(cast % 8), 0.12 + 0.4 * along];
                let is_first = cast.is_multiple_of(2);
                let [a, b] = parts.map(|part| if is_first { part } else { 1.0 - part });
                [x(a), z(b)]
            }
            Self::OnALine => [x(0.0), z(0.1 + 0.8 * along)],
            Self::OnACorner => [x(0.0), z(0.0)],
        };
        assert!(self.holds(place, size), "{self:?}: {place:?} of {size:?}");
        place
    }

    /// Whether `place` is where the name says, by the lines of the mesh as they are drawn. The
    /// third side of a triangle, across a piece, has to be a hundredth of the piece away.
    fn holds(self, place: [f32; 2], size: [f32; 2]) -> bool {
        let [x, z] = [0, 1].map(|axis| {
            let lines = (0..).map(|index| line(index, size[axis]));
            let past = lines.take_while(|line| *line <= place[axis]).count() as u32;
            let [from, to] = [past - 1, past].map(|index| f64::from(line(index, size[axis])));
            (f64::from(place[axis]) - from) / (to - from)
        });
        match self {
            Self::Inside => x > 0.0 && z > 0.0 && (x + z - 1.0).abs() > 0.01,
            Self::OnALine => x == 0.0 && z > 0.0,
            Self::OnACorner => x == 0.0 && z == 0.0,
        }
    }
}

/// What one cast of `shape` down 0.1 m from `height` takes, in cycles: the median of 15
/// rounds of 4,000 casts, and the shortest and the longest.
fn of_a_cast(
    app: &App,
    shape: &ColliderShape,
    height: f32,
    (foot, size): (Foot, [f32; 2]),
) -> [f64; 3] {
    let filter = QueryFilter::new();
    let world = physics(app);
    let places: Vec<Vec3> = (0..64)
        .map(|cast| foot.place(cast, size))
        .map(|[x, z]| Vec3::new(x, height, z))
        .collect();
    let mut rounds: Vec<f64> = (0..15)
        .map(|_| {
            let (clock, start) = (clock(), Instant::now());
            for cast in 0..4_000 {
                let from = places[cast % 64];
                let hit = world.shape_cast(shape, from, Quat::IDENTITY, Vec3::NEG_Y, 0.1, &filter);
                black_box(hit.expect("ground under the shape"));
            }
            start.elapsed().as_secs_f64() * 1e9 * clock / 4_000.0
        })
        .collect();
    rounds.sort_by(f64::total_cmp);
    [rounds[7], rounds[0], rounds[14]]
}

/// Asks the front wheels to push forward with `force`, in N, and the rear wheels back, so that
/// the car stands.
fn push(app: &mut App, car: Entity, force: f32) {
    let [front, rear] = [force, -force].map(|drive| WheelDrive {
        drive,
        ..WheelDrive::default()
    });
    kart::ask(app, car, front, rear);
}

/// What a step takes with a car that stands on the mesh, in the same three numbers. A car that
/// nothing drives falls asleep, and then its wheels look for no ground. With `at_work` its wheels
/// push with 1 N against each other, the other way in every step, and after each step every wheel
/// has to tell the force of that step: so it was made anew.
fn of_a_step(app: &mut App, at_work: bool) -> [f64; 3] {
    let car = kart::kart(app, Vec3::new(0.03, 0.0, 0.04));
    steps(app, 240);
    let mut force = 1.0;
    let mut round = || {
        let (clock, mut nanoseconds) = (clock(), 0.0);
        for _ in 0..200 {
            force = -force;
            if at_work {
                push(app, car, force);
            }
            let start = Instant::now();
            steps(app, 1);
            nanoseconds += start.elapsed().as_secs_f64() * 1e9;
            let told = kart::state(app, car)
                .wheels
                .iter()
                .zip([1.0, 1.0, -1.0, -1.0]);
            let as_asked = told.filter(|(wheel, way)| {
                wheel.ground.is_some() && (wheel.forward_force - way * force).abs() < 0.1
            });
            assert!(
                !at_work || as_asked.count() == 4,
                "{:?}",
                kart::state(app, car)
            );
            assert!(at_work || body(app, car).is_sleeping(), "nothing drives it");
        }
        nanoseconds * clock / 200.0
    };
    let mut rounds: Vec<f64> = (0..15).map(|_| round()).collect();
    rounds.sort_by(f64::total_cmp);
    app.world_mut().despawn(car);
    steps(app, 1);
    [rounds[7], rounds[0], rounds[14]]
}

#[test]
#[ignore = "a measurement: it prints times and checks nothing"]
fn measure_req_phys_018_a_cast_that_begins_in_a_mesh() {
    let ball = (ColliderShape::sphere(0.3), 0.3);
    let capsule = (ColliderShape::capsule(0.6, 0.3), 0.9);
    // The last are strips, twenty times as long as they are wide.
    for size in [[1.0; 2], [0.25; 2], [0.1; 2], [0.0125, 0.25_f32]] {
        let mut app = new_app();
        mesh(&mut app, size);
        steps(&mut app, 1);
        let near = 2.0 * (0.6 / size[0] + 1.0) * (0.6 / size[1] + 1.0);
        println!("the clock: {:.2} GHz", clock());
        println!("pieces of {size:?} m, some {near:.0} triangles near the shape");
        let size_name = size[0];
        for (name, (shape, standing)) in [("ball", &ball), ("capsule", &capsule)] {
            let feet = [
                ("inside", Foot::Inside),
                ("on-a-line", Foot::OnALine),
                ("on-a-corner", Foot::OnACorner),
            ];
            for (place, foot) in feet {
                let began = of_a_cast(&app, shape, standing - 0.05, (foot, size));
                println!("cast {size_name} {name} in-contact {place} {began:.0?}");
            }
            let over = of_a_cast(&app, shape, standing + 0.05, (Foot::Inside, size));
            println!("cast {size_name} {name} from-above inside {over:.0?}");
        }
        for (name, at_work) in [("asleep", false), ("at-work", true)] {
            println!(
                "step {size_name} car {name} {:.0?}",
                of_a_step(&mut app, at_work)
            );
        }
    }
}
