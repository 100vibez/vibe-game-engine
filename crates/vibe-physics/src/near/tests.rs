//! How far off a cast is, against the plane of the side that the shape meets, in `f64`
//! (REQ-PHYS-018, criterion 7; REQ-PHYS-020, criterion 9; issue #1401).

use glam::{DVec3, Quat, Vec3};

use super::*;
use crate::rapier::parry::shape::{
    Ball, Capsule, Cone, ConvexPolyhedron, Cuboid, Cylinder, TriMesh,
};

/// The shapes that move, each with the depth of its lowest point along a direction in its own
/// frame.
type Depth = fn(DVec3) -> f64;

fn shapes() -> [(&'static str, Box<dyn Shape>, Depth); 4] {
    [
        ("ball", Box::new(Ball::new(0.4)), |_| 0.4_f32.into()),
        ("capsule", Box::new(Capsule::new_y(0.6, 0.3)), |to| {
            f64::from(0.6_f32) * to.y.abs() + f64::from(0.3_f32)
        }),
        (
            "box",
            Box::new(Cuboid::new(Vec3::new(0.3, 0.9, 0.3))),
            |to| to.abs().dot(DVec3::from(Vec3::new(0.3, 0.9, 0.3))),
        ),
        ("cylinder", Box::new(Cylinder::new(0.9, 0.3)), |to| {
            f64::from(0.9_f32) * to.y.abs() + f64::from(0.3_f32) * to.x.hypot(to.z)
        }),
    ]
}

/// Numbers that look random and are the same in every run.
struct Numbers(u32);

impl Numbers {
    fn next(&mut self, from: f32, to: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        from + (to - from) * ((self.0 >> 8) as f32 / 16_777_216.0)
    }

    fn turn(&mut self) -> Quat {
        let turns = [
            self.next(-3.0, 3.0),
            self.next(-1.5, 1.5),
            self.next(-3.0, 3.0),
        ];
        Quat::from_euler(glam::EulerRot::YXZ, turns[0], turns[1], turns[2])
    }
}

/// A collider whose upper side is level in its own frame, at the height `top`.
struct Ground {
    shape: Box<dyn Shape>,
    top: f32,
}

fn grounds(half: f32) -> [(&'static str, Ground); 2] {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let corners = corners.map(|(x, z)| Vec3::new(x * half, 0.0, z * half));
    let mesh = TriMesh::new(corners.to_vec(), vec![[0, 2, 1], [0, 3, 2]]).expect("a mesh");
    let slab = Cuboid::new(Vec3::new(half, 0.5, half));
    let (slab, mesh): (Box<dyn Shape>, Box<dyn Shape>) = (Box::new(slab), Box::new(mesh));
    let ground = |shape, top| Ground { shape, top };
    [("box", ground(slab, 0.5)), ("mesh", ground(mesh, 0.0))]
}

/// What a set of casts showed.
#[derive(Default, Debug, Clone, Copy)]
struct Off {
    /// The largest error along the way, in metres.
    most: f64,
    missed: usize,
}

/// How the casts of a set go.
#[derive(Clone, Copy)]
struct Set {
    length: f32,
    is_slanted: bool,
    is_turned: bool,
}

const CASTS: usize = 500;

fn off(half: f32, ground: &Ground, by: usize, set: Set) -> Off {
    let shapes = shapes();
    let (_, shape, depth) = &shapes[by];
    let mut numbers = Numbers(17 + by as u32);
    let mut found = Off::default();
    for _ in 0..CASTS {
        let turn = if set.is_turned {
            numbers.turn()
        } else {
            Quat::IDENTITY
        };
        // In the frame of the collider, as the library works.
        let to = if set.is_slanted {
            let angle = numbers.next(-3.0, 3.0);
            Vec3::new(angle.cos(), -numbers.next(0.5, 2.0), angle.sin()).normalize()
        } else {
            Vec3::NEG_Y
        };
        // No shape reaches over the edge of the smallest ground.
        let inside = half - 1.9;
        let place = [numbers.next(-inside, inside), numbers.next(-inside, inside)];
        let place = Vec3::new(place[0], ground.top, place[1]);
        let down = turn.as_dquat().normalize().inverse() * DVec3::NEG_Y;
        let depth = depth(down);
        let height = depth as f32;
        let start = place + Vec3::Y * height - to * set.length;
        let truth = (DVec3::from(start).y - f64::from(ground.top) - depth) / -f64::from(to.y);
        let options = ShapeCastOptions {
            max_time_of_impact: set.length + 2.0,
            target_distance: 0.0,
            stop_at_penetration: true,
            compute_impact_geometry_on_penetration: true,
        };
        let pose = Pose::from_parts(start, turn);
        let hit = NEAR.cast_shapes(&pose, to, &*ground.shape, &**shape, options);
        match hit.expect("a pair that the library knows") {
            None => found.missed += 1,
            Some(hit) => {
                let error = (f64::from(hit.time_of_impact) - truth).abs();
                found.most = found.most.max(error);
            }
        }
    }
    found
}

/// The largest error of the casts is under a millimetre, whatever the size of the ground and
/// the length of the cast, and none misses. With the library alone casts of 1 m onto a ground
/// of 1 km are off by up to 0.3 m. It prints the errors in millimetres.
#[test]
fn req_phys_018_a_cast_is_exact_to_a_millimetre_on_any_side_from_any_distance() {
    let ways = [
        ("straight", false, false),
        ("slanted", true, false),
        ("turned", true, true),
    ];
    let lengths = [1.0, 10.0, 100.0, 400.0];
    for half in [2.0, 8.0, 50.0, 500.0] {
        for (name, ground) in &grounds(half) {
            let sets = ways
                .iter()
                .flat_map(|way| lengths.map(|length| (way, length)));
            for ((way, is_slanted, is_turned), length) in sets {
                let set = Set {
                    length,
                    is_slanted: *is_slanted,
                    is_turned: *is_turned,
                };
                let case = format!("{} m {name} {way} {length} m", 2.0 * half);
                each_shape_is_exact(&case, half, ground, set);
            }
        }
    }
}

fn each_shape_is_exact(case: &str, half: f32, ground: &Ground, set: Set) {
    for (by, (name, ..)) in shapes().iter().enumerate() {
        let off = off(half, ground, by, set);
        println!("{case} {name}: {:.4}", off.most * 1000.0);
        assert_eq!(off.missed, 0, "{case} {name}");
        assert!(off.most < 0.001, "{case} {name}: {} m", off.most);
    }
}

/// A plate that hangs over the edge of a ground, level or leaning by a part of a degree, comes
/// down. Where it leans it touches the edge, and its lowest corner is beside the ground.
#[test]
fn req_phys_018_a_leaning_plate_touches_the_edge_and_not_the_level_of_its_lowest_corner() {
    for half in [2.0, 50.0] {
        let plate = Cuboid::new(Vec3::new(3.0, 0.5, 0.5));
        for (name, ground) in &grounds(half) {
            for degrees in [0.0_f32, 0.001, 0.02, 0.1, 0.2, 0.25, 0.3, 1.0] {
                let angle = f64::from(degrees.to_radians());
                let rest = f64::from(ground.top) + 0.5 / angle.cos() + 2.0 * angle.tan();
                let start = Vec3::new(2.0 - half, (rest + 3.0) as f32, 0.0);
                let pose = Pose::from_parts(start, Quat::from_rotation_z(angle as f32));
                let options = ShapeCastOptions::with_max_time_of_impact(10.0);
                let hit = NEAR.cast_shapes(&pose, Vec3::NEG_Y, &*ground.shape, &plate, options);
                let hit = hit.expect("a pair that the library knows");
                let error = f64::from(hit.expect("it lands").time_of_impact) - 3.0;
                println!("{half} {name} {degrees}: {:.4} mm", error * 1000.0);
                assert!(error.abs() < 0.001, "{half} {name} {degrees}: {error} m");
            }
        }
    }
}

/// A character at a wall of 100 m: it keeps 0.02 m, starts within half a millimetre of that,
/// and moves 7 cm into the wall. No cast misses the wall, and none lets it go more than a
/// millimetre too far.
#[test]
fn req_phys_020_no_cast_along_a_large_wall_misses_it() {
    for (ground_name, ground) in &grounds(50.0) {
        for (name, shape, depth) in &shapes() {
            let depth = depth(DVec3::NEG_Y);
            let mut numbers = Numbers(5);
            for _ in 0..10_000 {
                let too_far = too_far(ground, &**shape, depth, &mut numbers);
                let too_far = too_far.expect("the cast meets the wall");
                assert!(too_far <= 0.001, "{ground_name} {name}: {too_far} m");
            }
        }
    }
}

/// How much further towards the wall than its skin a cast lets a shape go, from the next
/// place. `None` when it misses the wall.
fn too_far(ground: &Ground, shape: &dyn Shape, depth: f64, numbers: &mut Numbers) -> Option<f64> {
    let place = [numbers.next(-45.0, 45.0), numbers.next(-45.0, 45.0)];
    let height = ground.top + depth as f32 + 0.02 + numbers.next(-0.0005, 0.0005);
    let gap = f64::from(height) - f64::from(ground.top) - depth - f64::from(0.02_f32);
    let options = ShapeCastOptions {
        max_time_of_impact: 1.0,
        target_distance: 0.02,
        stop_at_penetration: false,
        compute_impact_geometry_on_penetration: true,
    };
    let to = Vec3::new(0.05, -0.05, 0.0);
    let pose = Pose::from_translation(Vec3::new(place[0], height, place[1]));
    let hit = NEAR.cast_shapes(&pose, to, &*ground.shape, shape, options);
    let hit = hit.expect("a pair that the library knows")?;
    Some(f64::from(hit.time_of_impact) * 0.05 - gap.max(0.0))
}

/// A cast onto a collider that is not cut gives what the library gives, in every bit: there it
/// is no better than before, and no worse.
#[test]
fn req_phys_018_a_cast_onto_a_collider_that_is_not_cut_is_that_of_the_library() {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let at = |half: f32, y: f32| corners.map(|(x, z)| Vec3::new(x * half, y, z * half));
    let hull = [at(60.0, -20.0), at(50.0, 0.5)].concat();
    let hull = ConvexPolyhedron::from_convex_hull(&hull).expect("a hull");
    let colliders: [(&str, Box<dyn Shape>); 5] = [
        ("cylinder", Box::new(Cylinder::new(25.0, 25.0))),
        ("capsule", Box::new(Capsule::new_y(25.0, 25.0))),
        ("hull", Box::new(hull)),
        ("cone", Box::new(Cone::new(25.0, 25.0))),
        ("ball", Box::new(Ball::new(50.0))),
    ];
    for (name, collider) in &colliders {
        for (moved, shape, _) in &shapes() {
            let hits = same_hits(&**collider, &**shape, &format!("{name} {moved}"));
            assert!(hits > 200, "{name} {moved}: only {hits} casts hit");
        }
    }
}

/// Compares 400 casts of `shape` onto `collider` with those of the library. Gives how many hit.
fn same_hits(collider: &dyn Shape, shape: &dyn Shape, name: &str) -> usize {
    let mut numbers = Numbers(3);
    let mut hits = 0;
    for index in 0..400 {
        let length = [0.1, 1.0, 10.0, 400.0][index % 4];
        let to = numbers.turn() * Vec3::X;
        let start = to * -(length + 24.0) + numbers.turn() * Vec3::X;
        let pose = Pose::from_parts(start, numbers.turn());
        let options = ShapeCastOptions::with_max_time_of_impact(length + 60.0);
        let cast = |by: &dyn QueryDispatcher| {
            let hit = by.cast_shapes(&pose, to, collider, shape, options);
            let hit = hit.expect("a pair that the library knows")?;
            Some((hit.time_of_impact, hit.normal1, hit.witness1))
        };
        let ours = cast(&NEAR);
        assert_eq!(ours, cast(&DefaultQueryDispatcher), "{name} {index}");
        hits += usize::from(ours.is_some());
    }
    hits
}
