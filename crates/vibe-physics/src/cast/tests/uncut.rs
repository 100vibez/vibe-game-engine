//! Casts onto colliders with round sides, and onto hulls (REQ-PHYS-018, criterion 7; issue
//! #1489). Each test measures the library alone too: this has to be under its bound, and where
//! the library is good by itself it has to stay so.

use super::truth::meets_round;
use super::*;
use crate::rapier::parry::shape::{Cone, ConvexPolyhedron, Triangle};

/// What a set of casts showed.
#[derive(Default, Debug)]
struct Both {
    /// With the library alone, and here.
    off: [Off; 2],
    casts: usize,
}

impl Both {
    /// Makes a cast with both. `each` is how many metres a time of 1 is.
    fn add(&mut self, cast: &Cast, truth: f64, each: f64) {
        self.casts += 1;
        let by: [&dyn QueryDispatcher; 2] = [&DefaultQueryDispatcher, &DISPATCHER];
        for (by, off) in by.into_iter().zip(&mut self.off) {
            let Cast {
                pose,
                to,
                collider,
                shape,
                options,
            } = *cast;
            let hit = by.cast_shapes(&pose, to, collider, shape, options);
            match hit.expect("a pair that the library knows") {
                None => off.missed += 1,
                Some(hit) => {
                    let error = (f64::from(hit.time_of_impact) - truth).abs() * each;
                    off.most = off.most.max(error);
                }
            }
        }
    }

    fn check(&self, case: &str) {
        let [before, after] = self.off;
        let [was, is] = [before, after].map(|off| off.most * 1000.0);
        println!(
            "{case}: library {was:.3} mm, {} missed; here {is:.3} mm, {} missed",
            before.missed, after.missed
        );
        assert!(self.casts >= 100, "{case}: only {} casts", self.casts);
        assert_eq!(after.missed, 0, "{case}");
        assert!(is < 0.5, "{case}: {is} mm");
    }
}

#[derive(Clone, Copy)]
struct Cast<'a> {
    pose: Pose,
    to: Vec3,
    collider: &'a dyn Shape,
    shape: &'a dyn Shape,
    options: ShapeCastOptions,
}

/// Where a shape is to meet a collider: a point of it and its normal there.
pub(super) type Place = fn(&mut Numbers) -> (Vec3, Vec3);

pub(super) struct Collider {
    pub(super) name: &'static str,
    pub(super) shape: Box<dyn Shape>,
    pub(super) place: Place,
    /// Half the length of the axis and the radius, for a round side. `None` for a flat one.
    pub(super) round: Option<(f32, f32)>,
}

fn on_ball(numbers: &mut Numbers) -> (Vec3, Vec3) {
    let normal = numbers.turn() * Vec3::X;
    (normal, normal)
}

fn on_side(numbers: &mut Numbers) -> (Vec3, Vec3) {
    let angle = numbers.next(-3.0, 3.0);
    let normal = Vec3::new(angle.cos(), 0.0, angle.sin());
    (normal + Vec3::Y * numbers.next(-0.6, 0.6), normal)
}

fn on_top(numbers: &mut Numbers) -> (Vec3, Vec3) {
    let place = [numbers.next(-0.6, 0.6), numbers.next(-0.6, 0.6)];
    (Vec3::new(place[0], 1.0, place[1]), Vec3::Y)
}

/// Colliders that reach `half` metres from their centre, with a flat top at that height.
pub(super) fn colliders(half: f32) -> [Collider; 5] {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let level = |width: f32, y: f32| corners.map(|(x, z)| Vec3::new(x * width, y, z * width));
    let hull = [level(1.2 * half, -half), level(half, half)].concat();
    let hull = ConvexPolyhedron::from_convex_hull(&hull).expect("a hull");
    let new = |name, shape, place, round| Collider {
        name,
        shape,
        place,
        round,
    };
    let cylinder = || Box::new(Cylinder::new(half, half));
    let capsule = Box::new(Capsule::new_y(half, half));
    [
        new(
            "ball",
            Box::new(Ball::new(half)),
            on_ball as Place,
            Some((0.0, half)),
        ),
        new("capsule", capsule, on_side, Some((half, half))),
        new(
            "side of a cylinder",
            cylinder(),
            on_side,
            Some((half, half)),
        ),
        new("top of a cylinder", cylinder(), on_top, None),
        new("top of a hull", Box::new(hull), on_top, None),
    ]
}

/// Casts of 1 to 400 m that stop at the collider, and those of a character: 7 cm, at its skin.
fn casts(half: f32, collider: &Collider, by: usize, is_long: bool) -> Both {
    let (_, shape, depth) = &shapes()[by];
    let mut numbers = Numbers(99 + by as u32);
    let mut both = Both::default();
    for index in 0..240 {
        let turn = if index / 4 % 3 == 2 {
            numbers.turn()
        } else {
            Quat::IDENTITY
        };
        let (place, normal) = (collider.place)(&mut numbers);
        let slant = numbers.turn() * Vec3::X;
        let slant = (slant - normal * slant.dot(normal)).normalize() * numbers.next(0.0, 1.0);
        let down = depth(turn.as_dquat().normalize().inverse() * -DVec3::from(normal));
        // The lowest point of the shape comes to the place.
        let map = shape.as_support_map().expect("a convex shape");
        let low = turn * map.local_support_point(turn.inverse() * -normal);
        let rest = place * half - low;
        let (start, to, keep, longest) = if is_long {
            let length = [1.0, 10.0, 100.0, 400.0][index % 4];
            let to = (slant - normal).normalize();
            (rest - to * length, to, 0.0, length + 2.0)
        } else {
            let over = 0.02 + numbers.next(-0.0005, 0.0005);
            (rest + normal * over, (slant - normal) * 0.05, 0.02, 1.0)
        };
        let pose = Pose::from_parts(start, turn);
        let truth = match collider.round {
            Some(round) => meets_round(by, round, (&pose, to), (keep, longest.into())),
            None => {
                let height = f64::from(start.y) - f64::from(half) - down - f64::from(keep);
                Some((height / -f64::from(to.y)).max(0.0))
            }
        };
        let cast = Cast {
            pose,
            to,
            collider: &*collider.shape,
            shape: &**shape,
            options: ShapeCastOptions {
                max_time_of_impact: longest,
                target_distance: keep,
                stop_at_penetration: is_long,
                compute_impact_geometry_on_penetration: true,
            },
        };
        // Beside a small round collider some go past it.
        if let Some(truth) = truth {
            both.add(&cast, truth, to.length().into());
        }
    }
    both
}

/// With the library alone the casts onto a capsule, a cylinder and a hull of 100 m are off by
/// up to 19 mm, and some miss. On a ball of that size it is good by itself, on a small one not:
/// see the next test.
#[test]
fn req_phys_018_a_cast_onto_a_round_side_or_a_hull_is_exact_to_a_millimetre() {
    for half in [1.0, 5.0, 50.0] {
        for collider in &colliders(half) {
            for (by, (shape, ..)) in shapes().iter().enumerate() {
                let case = format!("{} m, {}, {shape}", 2.0 * half, collider.name);
                casts(half, collider, by, true).check(&format!("{case}, long"));
                casts(half, collider, by, false).check(&format!("{case}, character"));
            }
        }
    }
}

/// Balls of 0.2 m to 1 km onto each other, up to a grazing hit. The library has a formula for the
/// pair, in `f32`: at 400 m it is off by 159 mm for two balls of 0.8 m, and some miss.
#[test]
fn req_phys_018_a_cast_of_a_ball_onto_a_ball_is_exact_to_a_millimetre() {
    for large in [0.4_f32, 1.0, 5.0, 50.0, 500.0] {
        for small in [0.1_f32, 0.4] {
            for length in [1.0_f32, 10.0, 100.0, 400.0] {
                ball_onto_ball((large, small), length);
            }
        }
    }
}

fn ball_onto_ball((large, small): (f32, f32), length: f32) {
    let mut numbers = Numbers(3);
    let radii = f64::from(large) + f64::from(small);
    for index in 0..200 {
        let to = numbers.turn() * Vec3::X;
        let side = to.cross(numbers.turn() * Vec3::X).normalize();
        // How far the way passes from the middle of the collider, in radii.
        let beside = if index % 4 == 0 {
            0.98
        } else {
            numbers.next(0.0, 0.9)
        };
        let end = (side * beside - to * (1.0 - beside * beside).sqrt()) * (large + small);
        let start = end - to * length;
        let options = ShapeCastOptions::with_max_time_of_impact(length + 1.0);
        let way = (&Pose::from_translation(start), to);
        let hit = hit(way, &Ball::new(large), &Ball::new(small), options);
        let case = format!("{large} {small} {length} {index}: {hit:?}");
        let hit = hit.unwrap_or_else(|| panic!("{case}: missed"));
        let (start, to) = (DVec3::from(start), DVec3::from(to));
        let closest = -start.dot(to) / to.length_squared();
        let across = (start + to * closest).length_squared();
        let truth = closest - ((radii * radii - across) / to.length_squared()).sqrt();
        let error = f64::from(hit.time_of_impact) - truth;
        assert!(error.abs() < 0.0001, "{case}: {error} m");
        assert!(hit.normal1.is_normalized(), "{case}");
    }
}

/// A ball on the side of a cone, in the plane of its axis, where the side is a line. With the
/// library alone it is off by up to 0.6 mm at 2 m, 3 mm at 10 m and 0.27 m at 50 m.
#[test]
fn req_phys_018_a_cast_onto_a_cone_is_exact_to_a_millimetre() {
    let radius = 0.4_f32;
    for half in [1.0_f32, 5.0, 25.0] {
        let cone = Cone::new(half, half);
        let mut numbers = Numbers(7);
        let mut both = Both::default();
        for index in 0..1200 {
            let length = [1.0, 10.0, 100.0, 400.0][index % 4];
            let angle = numbers.next(-3.0, 3.0);
            let out = Vec3::new(angle.cos(), 0.0, angle.sin());
            // The side goes from the rim, `half` out and `half` down, to the tip, `half` up.
            let (across, up) = (2.0 / 5.0_f64.sqrt(), 1.0 / 5.0_f64.sqrt());
            let normal = out * across as f32 + Vec3::Y * up as f32;
            let along = Vec3::Y * across as f32 - out * up as f32;
            let part = numbers.next(0.3, 0.7);
            let place = out * half * (1.0 - part) + Vec3::Y * half * (2.0 * part - 1.0);
            let to = (along * numbers.next(-0.8, 0.8) - normal).normalize();
            let start = place + normal * radius - to * length;
            let gap = |time: f64| {
                let place = DVec3::from(start) + DVec3::from(to) * time;
                let out = place.x.hypot(place.z) - f64::from(half);
                out * across + (place.y + f64::from(half)) * up - f64::from(radius)
            };
            let truth = super::truth::first_time(gap, f64::from(length) + 0.1);
            let cast = Cast {
                pose: Pose::from_translation(start),
                to,
                collider: &cone,
                shape: &Ball::new(radius),
                options: ShapeCastOptions::with_max_time_of_impact(length + 2.0),
            };
            both.add(&cast, truth.expect("they meet"), 1.0);
        }
        both.check(&format!("{} m, cone", 2.0 * half));
    }
}

/// Hulls of any form that are cast onto hulls, cones, cylinders and triangles of any form. Where
/// one stops, its point of the hit and that of the collider are as far apart as the cast keeps,
/// so the shapes are no further apart than that. And the library, which measures up to 1.5 mm
/// too much here, finds nothing nearer, there and before.
#[test]
fn req_phys_018_a_hull_that_is_cast_stops_where_its_distance_is_what_it_keeps() {
    let mut numbers = Numbers(1234);
    let mut hits = 0;
    for round in 0..60 {
        let half = [0.2_f32, 1.0, 3.0][round % 3];
        let mut points = |size: f32| [(); 24].map(|()| numbers.turn() * Vec3::X * size);
        let [large, small] = [points(half), points(0.7)];
        let hull = |points: &[Vec3]| ConvexPolyhedron::from_convex_hull(points).expect("a hull");
        let shape = hull(&small);
        let colliders: [Box<dyn Shape>; 5] = [
            Box::new(hull(&large)),
            Box::new(Triangle::new(large[0], large[1], large[2])),
            Box::new(Cuboid::new(Vec3::new(half, half * 0.01, half))),
            Box::new(Cylinder::new(half * 0.1, half)),
            Box::new(Cone::new(half, half)),
        ];
        for (number, collider) in colliders.iter().enumerate() {
            let case = format!("{half} {number}");
            hits += keeps_its_distance(&case, half, (&**collider, &shape), &mut numbers);
        }
    }
    assert!(hits > 5000, "only {hits} hit");
}

/// Makes 40 casts of a pair. Gives how many hit.
fn keeps_its_distance(
    case: &str,
    half: f32,
    (collider, shape): (&dyn Shape, &dyn Shape),
    numbers: &mut Numbers,
) -> usize {
    let mut hits = 0;
    for index in 0..40 {
        let keep = [0.0, 0.02][index % 2];
        let to = numbers.turn() * Vec3::X;
        let aim = numbers.turn() * Vec3::X * half * 0.5;
        let pose = Pose::from_parts(aim - to * 8.0, numbers.turn());
        let options = ShapeCastOptions {
            target_distance: keep,
            ..ShapeCastOptions::with_max_time_of_impact(20.0)
        };
        let Some(hit) = hit((&pose, to), collider, shape, options) else {
            continue;
        };
        hits += 1;
        let distance = |time: f32| {
            let there = Pose::from_parts(pose.translation + to * time, pose.rotation);
            let apart = DefaultQueryDispatcher.distance(&there, collider, shape);
            apart.expect("a pair that the library knows").distance
        };
        let at = distance(hit.time_of_impact) - keep;
        let before = distance(hit.time_of_impact - 0.05) - keep;
        let case = format!("{case} {index}: {at} {before} {hit:?}");
        assert!(at > -0.0002 && before > 0.0, "{case}");
        let on_shape = pose * hit.witness2 + to * hit.time_of_impact;
        let apart = on_shape.distance(hit.witness1) - keep;
        assert!(apart.abs() < 0.0001, "{case}: {apart}");
        let off = |of: &dyn Shape, point| of.distance_to_local_point(point, true);
        assert!(off(collider, hit.witness1) < 0.0001, "{case}");
        assert!(off(shape, hit.witness2) < 0.0001, "{case}");
    }
    hits
}
