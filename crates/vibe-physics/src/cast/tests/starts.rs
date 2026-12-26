//! How casts start and end, and what a hit says beside its time (REQ-PHYS-018).

use super::*;
use crate::rapier::parry::shape::{Cone, ConvexPolyhedron};

fn colliders(half: f32) -> Vec<Box<dyn Shape>> {
    let corners = [-half, half].map(|x| [-half, half].map(|z| Vec3::new(x, -half, z)));
    let corners = [corners.as_flattened(), &[Vec3::Y * half]].concat();
    let hull = ConvexPolyhedron::from_convex_hull(&corners).expect("a hull");
    vec![
        Box::new(Cuboid::new(Vec3::splat(half))),
        Box::new(Cylinder::new(half, half)),
        Box::new(Capsule::new_y(half, half)),
        Box::new(Cone::new(half, half)),
        Box::new(Ball::new(half)),
        Box::new(hull),
        grounds(half)[1].1.shape.clone_dyn(),
    ]
}

/// The two points of a hit are the same place when the shape is there: the point of the shape
/// is as far from that of the collider as the cast keeps, along the normal. And the second
/// normal is the first, in the frame of the shape.
#[test]
fn req_phys_018_the_points_and_the_normals_of_a_hit_are_those_of_the_place_it_ends() {
    for half in [2.0, 50.0] {
        for (number, collider) in colliders(half).iter().enumerate() {
            for (name, shape, _) in &shapes() {
                let case = format!("{half} {number} {name}");
                points_and_normals(&case, half, (&**collider, &**shape));
            }
        }
    }
}

fn points_and_normals(case: &str, half: f32, (collider, shape): (&dyn Shape, &dyn Shape)) {
    let mut numbers = Numbers(31);
    let mut hits = 0;
    for index in 0..200 {
        let keep = [0.0, 0.02, 0.5][index % 3];
        let to = numbers.turn() * Vec3::X;
        let aim = numbers.turn() * Vec3::X * half * 0.5;
        let pose = Pose::from_parts(aim - to * (3.0 * half + 3.0), numbers.turn());
        let options = ShapeCastOptions {
            target_distance: keep,
            ..ShapeCastOptions::with_max_time_of_impact(6.0 * half + 3.0)
        };
        let Some(hit) = hit((&pose, to), collider, shape, options) else {
            continue;
        };
        hits += 1;
        let case = format!("{case} {index}: {hit:?}");
        let on_shape = pose * hit.witness2 + to * hit.time_of_impact;
        let apart = on_shape - hit.witness1 - hit.normal1 * keep;
        assert!(apart.length() < 0.0002, "{case}: {apart}");
        let turned = pose.rotation * hit.normal2 + hit.normal1;
        assert!(turned.length() < 0.000_01, "{case}: {turned}");
        assert!(hit.normal1.is_normalized(), "{case}");
        assert!(hit.normal1.dot(to) <= 0.0, "{case}");
    }
    assert!(hits > 60, "{case}: only {hits} hit");
}

/// No hit is later than the cast may be long, and one just within it is found.
#[test]
fn req_phys_018_no_hit_is_later_than_the_longest_time() {
    for half in [2.0, 50.0] {
        for (_, ground) in &grounds(half) {
            for (name, shape, depth) in &shapes() {
                let down = depth(DVec3::NEG_Y) as f32;
                ends_in_time(&format!("{half} {name}"), ground, (&**shape, down));
            }
        }
    }
}

fn ends_in_time(case: &str, ground: &Ground, (shape, down): (&dyn Shape, f32)) {
    let mut numbers = Numbers(41);
    for _ in 0..1000 {
        let height = numbers.next(1.0, 100.0);
        let pose = Pose::from_translation(Vec3::Y * (ground.top + down + height));
        let cast = |longest: f32| {
            let options = ShapeCastOptions::with_max_time_of_impact(longest);
            let hit = hit((&pose, Vec3::NEG_Y), &*ground.shape, shape, options);
            let is_in_time = hit.is_none_or(|hit| hit.time_of_impact <= longest);
            assert!(is_in_time, "{case} {height} {longest}: {hit:?}");
            hit.is_some()
        };
        cast(height);
        assert!(!cast(height - 0.0005), "{case} {height}");
        assert!(cast(height + 0.0005), "{case} {height}");
    }
}

/// A shape that starts at a side, in it by a little or deep in it: the hit is at time zero with
/// the normal of the side. When it leaves and the cast lets it, there is none, and so when it
/// goes along the side.
#[test]
fn req_phys_018_a_cast_that_starts_at_a_side_or_in_it() {
    for half in [2.0_f32, 50.0] {
        for (number, collider) in colliders(half)[..2].iter().enumerate() {
            for (name, shape, depth) in &shapes() {
                let rest = half + depth(DVec3::NEG_Y) as f32;
                // Deeper than that in a cylinder of 100 m the library sometimes finds a hit on
                // the way out (issue #1497).
                let case = format!("{half} {number} {name}");
                let start = |deep| starts_at(&case, rest - deep, (&**collider, &**shape));
                let casts = [0.0, 0.0001, 0.01].map(start);
                assert!(casts[0](Vec3::X).is_none(), "{case}");
            }
        }
    }
}

/// Checks the casts straight in and straight out. Gives the cast that may leave.
fn starts_at<'a>(
    case: &str,
    height: f32,
    (collider, shape): (&'a dyn Shape, &'a dyn Shape),
) -> impl Fn(Vec3) -> Option<ShapeCastHit> + 'a {
    let pose = Pose::from_translation(Vec3::new(0.3, height, 0.2));
    let cast = move |to, stops| {
        let options = ShapeCastOptions {
            stop_at_penetration: stops,
            ..ShapeCastOptions::with_max_time_of_impact(5.0)
        };
        hit((&pose, to), collider, shape, options)
    };
    for stops in [true, false] {
        let hit = cast(Vec3::NEG_Y, stops).expect("it is there");
        assert!(hit.time_of_impact < 0.000_02, "{case}: {hit:?}");
        assert!(hit.normal1.y > 0.999, "{case}: {hit:?}");
    }
    assert!(cast(Vec3::Y, false).is_none(), "{case}");
    move |to| cast(to, false)
}
