//! Over a triangle or a box with far corners that is not level, the measure is as exact as
//! over a small one (REQ-PHYS-022, criterion 4; issue #1418).

use super::*;

/// How far the lowest point of a shape of [`shapes`] is from its centre, against the normal
/// of a plane.
fn depth(name: &str, normal: Vec3) -> f32 {
    let across = normal.with_y(0.0);
    match name {
        "capsule" => 0.6 * normal.y + 0.3,
        "ball" => 0.4,
        "box" => 0.9 * normal.y + 0.3 * (across.x.abs() + across.z.abs()),
        _ => 0.9 * normal.y + 0.3 * across.length(),
    }
}

/// A triangle with a point of its inside at the origin, turned.
fn triangle(half: f32, turn: Quat) -> Collider {
    let corners = [(-1.0, -0.75), (0.0, 1.1), (1.0, -0.75)];
    let mut triangles = Triangles::default();
    triangles.add(corners.map(|(x, z)| turn * (Vec3::new(x, 0.0, z) * half)));
    triangles.collider(Pose::IDENTITY)
}

/// A box a metre thick with the middle of its top at the origin, turned.
fn slab(half: f32, turn: Quat) -> Collider {
    let pose = Pose::from_parts(turn * Vec3::Y * -0.5, turn);
    ColliderBuilder::cuboid(half, 0.5, half)
        .position(pose)
        .build()
}

/// The largest error of the measure over a ground whose top goes through the origin, turned
/// by `tilt` degrees, in metres, and at how many of 200 places it gave no answer.
fn error((name, shape): (&str, &dyn Shape), collider: &Collider, tilt: f32) -> (f32, usize) {
    let turn = Quat::from_rotation_z(tilt.to_radians());
    let normal = turn * Vec3::Y;
    let (mut largest, mut without) = (0.0_f32, 0);
    for index in 0..200 {
        let (i, j) = ((index % 20) as f32, (index / 20) as f32);
        let (x, z) = (-0.13 + 0.0137 * i, -0.08 + 0.0171 * j);
        let centre = Vec3::new(x, x * tilt.to_radians().tan() + 1.4, z);
        let pose = Pose::from_translation(centre);
        let probe = Probe {
            shape,
            pose: &pose,
            skin: SKIN,
            reach: REACH,
        };
        let right = (centre.dot(normal) - depth(name, normal) - SKIN) / normal.y;
        let handle = ColliderHandle::invalid();
        match known(probe.onto(&DefaultQueryDispatcher, handle, collider)) {
            Some(found) => largest = largest.max((found.distance - right).abs()),
            None => without += 1,
        }
    }
    (largest, without)
}

/// The grounds of a kind over which the measure is off by more than 1 µm for a shape, or gives
/// no answer at a place.
fn inexact(make: fn(f32, Quat) -> Collider) -> Vec<String> {
    let grounds =
        [2.0, 10.0, 40.0, 200.0, 500.0].map(|half| [0.0, 0.6, 10.0, 30.0].map(|tilt| (half, tilt)));
    let mut wrong = Vec::new();
    for (half, tilt) in grounds.into_iter().flatten() {
        let collider = make(half, Quat::from_rotation_z(f32::to_radians(tilt)));
        for (name, shape, _) in &shapes() {
            let (largest, without) = error((name, shape.as_ref()), &collider, tilt);
            if largest > 1.0e-6 || without > 0 {
                let off = largest * 1.0e6;
                wrong.push(format!(
                    "{name}, {half} m, {tilt}°: {off:.1} µm, no answer at {without}"
                ));
            }
        }
    }
    wrong
}

// REQ-PHYS-022, criterion 4
#[test]
fn req_phys_022_the_measure_is_exact_over_a_large_triangle_that_is_not_level() {
    let wrong = inexact(triangle);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// REQ-PHYS-022, criterion 4
#[test]
fn req_phys_022_the_measure_is_exact_over_a_large_box_that_is_not_level() {
    let wrong = inexact(slab);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A triangle that leans, with the middle of one side at the origin and that side along Z
/// before the turn. The rest of it is on the side of -X.
fn with_a_side(half: f32, turn: Quat) -> Collider {
    let corners = [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0)];
    let mut triangles = Triangles::default();
    triangles.add(corners.map(|(x, z)| turn * (Vec3::new(x, 0.0, z) * half)));
    triangles.collider(Pose::IDENTITY)
}

/// The largest difference between the answers over the side of a triangle of `half` metres
/// and over the same side of one of 1.5 m, and at how many of 60 places only one answers.
fn difference(shape: &dyn Shape, half: f32, turn: Quat) -> (f32, usize) {
    let (large, small) = (with_a_side(half, turn), with_a_side(1.5, turn));
    let (mut largest, mut one_only) = (0.0_f32, 0);
    for index in 0..60 {
        let (i, j) = ((index % 12) as f32, (index / 12) as f32);
        let pose = Pose::from_translation(Vec3::new(-0.05 + 0.031 * i, 1.4, -0.08 + 0.037 * j));
        let probe = Probe {
            shape,
            pose: &pose,
            skin: SKIN,
            reach: REACH,
        };
        let onto = |collider| {
            let found = probe.onto(&DefaultQueryDispatcher, ColliderHandle::invalid(), collider);
            known(found).map(|ground| ground.distance)
        };
        match (onto(&large), onto(&small)) {
            (Some(one), Some(other)) => largest = largest.max((one - other).abs()),
            (None, None) => {}
            _ => one_only += 1,
        }
    }
    (largest, one_only)
}

/// The turns of the triangles of the next test: degrees about Z, then about X.
const TURNS: [(f32, f32); 5] = [
    (0.0, 0.0),
    (0.6, 0.3),
    (10.0, -4.0),
    (-30.0, 7.0),
    (80.0, 5.0),
];

// REQ-PHYS-022, criterion 4. Not the cylinder: the closest points of the library are rough for
// it at the side of a small triangle too.
#[test]
fn req_phys_022_the_side_of_a_large_triangle_is_measured_as_that_of_a_small_one() {
    let grounds = [10.0, 40.0, 200.0].map(|half| TURNS.map(|turn| (half, turn)));
    let mut wrong = Vec::new();
    for (half, (about_z, about_x)) in grounds.into_iter().flatten() {
        let turn = Quat::from_rotation_z(about_z.to_radians())
            * Quat::from_rotation_x(about_x.to_radians());
        for (name, shape, _) in &shapes()[..3] {
            let (largest, one_only) = difference(shape.as_ref(), half, turn);
            if largest > 1.0e-6 || one_only > 0 {
                let off = largest * 1.0e6;
                wrong.push(format!(
                    "{name}, {half} m, {about_z}° and {about_x}°: {off:.1} µm, one only at {one_only}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
