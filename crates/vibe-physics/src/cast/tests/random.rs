//! Casts of random shapes onto random colliders (REQ-PHYS-018, criterion 7).

use super::search::Pair;
use super::*;
use crate::rapier::parry::shape::{Cone, ConvexPolyhedron, Triangle};

fn points(numbers: &mut Numbers, size: f32) -> [Vec3; 24] {
    [(); 24].map(|()| numbers.turn() * Vec3::X * size)
}

fn hull(numbers: &mut Numbers, size: f32) -> ConvexPolyhedron {
    let points = points(numbers, size);
    ConvexPolyhedron::from_convex_hull(&points).expect("a hull")
}

/// Solids, plates and rods that reach `half` metres or a little more from their centre.
fn colliders(numbers: &mut Numbers, half: f32) -> [Box<dyn Shape>; 8] {
    let [a, b, c, ..] = points(numbers, half);
    [
        Box::new(hull(numbers, half)),
        Box::new(Triangle::new(a, b, c)),
        Box::new(Cuboid::new(Vec3::new(half, half * 0.01, half))),
        Box::new(Cylinder::new(half * 0.1, half)),
        Box::new(Cylinder::new(half, half * 0.05)),
        Box::new(Cone::new(half, half)),
        Box::new(Capsule::new_y(half, half * 0.2)),
        Box::new(Ball::new(half)),
    ]
}

fn moved(numbers: &mut Numbers) -> Vec<Box<dyn Shape>> {
    let mut moved: Vec<_> = shapes().into_iter().map(|(_, shape, _)| shape).collect();
    moved.push(Box::new(hull(numbers, 0.7)));
    moved.push(Box::new(Cone::new(0.5, 0.4)));
    moved.push(Box::new(Cuboid::new(Vec3::new(20.0, 0.1, 20.0))));
    moved
}

/// How a set of casts ended.
#[derive(Default, Debug)]
struct Ends {
    hits: usize,
    at_start: usize,
    /// Left to the library because the search did not end.
    unknown: usize,
    /// The largest difference between the distance where a cast stops and the one it keeps.
    most: f64,
}

/// Casts one pair 150 times and checks each end by the distance of the two shapes, which is
/// searched anew at that place.
fn cast_a_pair(
    (collider, shape): (&dyn Shape, &dyn Shape),
    half: f32,
    numbers: &mut Numbers,
    ends: &mut Ends,
) {
    const LONGEST: f32 = 2000.0;
    for index in 0..150 {
        let to = numbers.turn() * Vec3::X;
        let aim = numbers.turn() * Vec3::X * half * numbers.next(0.0, 1.0);
        let over = if index % 3 == 0 { 0.0 } else { half };
        let length = [0.05, 1.0, 30.0, 300.0][index % 4] + over;
        let keep = [0.0_f32, 0.02][index % 2];
        let pose = Pose::from_parts(aim - to * length, numbers.turn());
        let pair = Pair::new(collider, shape, &pose).expect("convex shapes");
        // Below zero where the shapes overlap.
        let over = |time: f64| pair.distance_after(to, time).unwrap_or(-1.0) - f64::from(keep);
        match pair.cast(to, (keep, LONGEST)) {
            Found::Unknown => ends.unknown += 1,
            Found::AtStart(_) => ends.at_start += 1,
            Found::Hit(contact) => {
                ends.hits += 1;
                let left = over(contact.time);
                // Without a distance to keep, touching is the end that is looked for.
                if keep > 0.0 || left > 0.0 {
                    ends.most = ends.most.max(left.abs());
                }
            }
            Found::Nothing => {
                let (_, nearest) = truth::lowest(0.0, LONGEST.into(), over);
                assert!(nearest > -0.0005, "{half} {index}: missed by {nearest} m");
            }
        }
    }
}

fn random_casts(rounds: usize) {
    let mut numbers = Numbers(1234);
    let mut ends = Ends::default();
    for round in 0..rounds {
        let half = [0.2, 1.0, 5.0, 50.0, 500.0][round % 5];
        let colliders = colliders(&mut numbers, half);
        let moved = moved(&mut numbers);
        for collider in &colliders {
            for shape in &moved {
                cast_a_pair((&**collider, &**shape), half, &mut numbers, &mut ends);
            }
        }
    }
    println!("{} casts: {ends:?}", rounds * 8 * 7 * 150);
    assert_eq!(ends.unknown, 0, "searches without an end");
    assert!(ends.hits > rounds * 4000, "{ends:?}");
    assert!(ends.most < 0.0005, "{ends:?}");
}

/// 42,000 casts of shapes and colliders of 0.4 m to 1 km. None misses, each stops where it is
/// as near as it may be, and none is left to the library.
#[test]
fn req_phys_018_random_casts_end_where_they_should() {
    random_casts(5);
}

/// The same with 504,000 casts.
#[test]
#[ignore = "takes some seconds; a part of it runs by default"]
fn req_phys_018_many_random_casts_end_where_they_should() {
    random_casts(60);
}
