//! The real edges of a cooked mesh still carry and push what meets them, and what is left
//! at a corner where every face is cut through it (REQ-PHYS-047, issue #1725).

mod common;
mod kart;
mod wall;

use common::*;
use glam::Vec3;
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;
use wall::{cooked, Mesh};

/// Two ridges along z, `apart` m from each other and 12 m long, with a valley between them
/// and a slope of 45 degrees on every side: the ridges are edges where the surface folds
/// outward by 90 degrees, cut by a seam at every metre. The middle between them is `at`,
/// which is also how far the triangles are from the origin of their collider.
fn rails(apart: f32, at: Vec3) -> Mesh {
    let half = apart / 2.0;
    let section = [
        (-half - 0.5, -0.5),
        (-half, 0.0),
        (0.0, -half),
        (half, 0.0),
        (half + 0.5, -0.5),
    ];
    let mut vertices = Vec::new();
    for ring in 0..13 {
        for (x, y) in section {
            vertices.push(at + Vec3::new(x, y, ring as f32 - 6.0));
        }
    }
    let mut indices = Vec::new();
    for ring in 0..12_u32 {
        for strip in 0..4_u32 {
            let (a, b) = (ring * 5 + strip, ring * 5 + 5 + strip);
            indices.push([a, b, a + 1]);
            indices.push([a + 1, b, b + 1]);
        }
    }
    (vertices, indices)
}

/// A body lies across the two ridges for two seconds. Returns how far it went to the side
/// and how far down, in m, and its speed at the end, in m/s.
fn on_rails(
    apart: f32,
    at: Vec3,
    height: f32,
    body: impl FnOnce(&mut App, Vec3) -> Entity,
) -> [f32; 3] {
    let mut app = app();
    app.world_mut()
        .spawn((Transform::IDENTITY, cooked(rails(apart, at))));
    steps(&mut app, 1);
    let start = at + Vec3::Y * height;
    let entity = body(&mut app, start);
    steps(&mut app, 120);
    let moved = body_position(&app, entity) - start;
    let speed = common::body(&app, entity).linvel().length();
    [moved.x.abs(), -moved.y, speed]
}

fn ball(app: &mut App, at: Vec3) -> Entity {
    let ball = (
        Transform::from_position(at),
        RigidBodyType::Dynamic,
        Collider::sphere(0.1),
    );
    app.world_mut().spawn(ball)
}

fn kart_shell(app: &mut App, at: Vec3) -> Entity {
    let pose = Transform::from_position(at);
    let shell = (pose, RigidBodyType::Dynamic, kart::shell(), kart::mass());
    app.world_mut().spawn(shell)
}

fn car_shell(app: &mut App, at: Vec3) -> Entity {
    let (shell, mass) = wall::shell();
    let pose = Transform::from_position(at);
    app.world_mut()
        .spawn((pose, RigidBodyType::Dynamic, shell, mass))
}

#[test]
fn req_phys_047_an_edge_carries_a_ball_a_kart_and_a_car_near_and_far() {
    // A point that the library puts on an edge is there to the last digit, which 4 km from
    // the origin of a collider is a quarter of a millimetre. Within one millimetre a point
    // counts as on the edge: so the edge carries a body there as it does at the origin.
    // The ball lies 30 degrees to each side on its two ridges; the boxes lie flat on them.
    for far in [0.0_f32, 4000.0] {
        let at = Vec3::new(far, 0.0, far);
        let cases = [
            ("a ball of 0.1 m", on_rails(0.1, at, 0.086_602_54, ball)),
            (
                "the shell of the kart",
                on_rails(1.0, at, -0.15, kart_shell),
            ),
            ("the shell of the car", on_rails(1.4, at, -0.12, car_shell)),
        ];
        for (name, [aside, down, speed]) in cases {
            let told = format!("{name}, {far} m out: {aside} m aside, {down} m down, {speed} m/s");
            println!("{told}");
            assert!(
                aside < 0.002 && down.abs() < 0.003 && speed < 0.02,
                "{told}"
            );
        }
    }
}

/// How the faces of a block that have a certain corner are cut in two: along a seam through
/// that corner, or along the other one, past it.
#[derive(Debug, Clone, Copy)]
enum Cut {
    Through(u32),
    Past(u32),
}

/// A block between two corners as 12 triangles, its faces cut in two as `cut` says. Its
/// corners are numbered by one for x, two for y and four for z.
fn block(low: Vec3, high: Vec3, cut: Cut) -> Mesh {
    let corner = |number: u32| {
        let pick = |bit: u32, low: f32, high: f32| if number & bit == 0 { low } else { high };
        Vec3::new(
            pick(1, low.x, high.x),
            pick(2, low.y, high.y),
            pick(4, low.z, high.z),
        )
    };
    let faces: [[u32; 4]; 6] = [
        [0, 4, 6, 2],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
    ];
    let mut indices = Vec::new();
    for mut face in faces {
        let at = |wanted: u32| face.iter().position(|&corner| corner == wanted);
        let first = match cut {
            Cut::Through(corner) => at(corner),
            Cut::Past(corner) => at(corner).map(|at| (at + 1) % 4),
        };
        face.rotate_left(first.unwrap_or(0));
        let [a, b, c, d] = face;
        indices.push([a, b, c]);
        indices.push([a, c, d]);
    }
    ((0..8).map(corner).collect(), indices)
}

/// How many seams inside the faces of a block end at a corner of it: three faces meet there,
/// and each has one triangle at the corner, or two when its seam ends there.
fn seams_at((_, indices): &Mesh, corner: u32) -> usize {
    let at_it = indices.iter().filter(|of| of.contains(&corner));
    at_it.count() - 3
}

/// A ball of the size of a wheel, 0.3 m, goes over a floor at 3 m/s onto the edge of a
/// step. Returns where it is and how fast after each of 90 steps.
fn onto_a_step(step: Collider, at: Transform) -> Vec<(Vec3, Vec3)> {
    let mut app = app();
    let floor = (
        Transform::from_xyz(0.0, -0.5, 0.0),
        Collider::cuboid(20.0, 0.5, 20.0),
    );
    app.world_mut().spawn(floor);
    app.world_mut().spawn((at, step));
    steps(&mut app, 1);
    let wheel = (
        Transform::from_xyz(-1.0, 0.3, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.3),
        Velocity::linear(Vec3::X * 3.0),
    );
    let entity = app.world_mut().spawn(wheel);
    let mut seen = Vec::new();
    for _ in 0..90 {
        steps(&mut app, 1);
        let body = common::body(&app, entity);
        seen.push((body.position().translation, body.linvel()));
    }
    seen
}

#[test]
fn req_phys_047_the_edge_of_a_kerb_pushes_a_wheel_as_that_of_a_box_does() {
    // The edge of a step takes a ball of 0.3 m in a direction that is 45 degrees from
    // upright for a step of 88 mm and 49.5 for one of 105 mm: a real fold, and the
    // direction lies between the normals of its two faces. The ball goes up the step as it
    // does up a box, whatever way the faces of the step are cut.
    for (degrees, height) in [(45.0_f32, 0.087_87_f32), (49.5, 0.105), (57.0, 0.136_6)] {
        let half = Vec3::new(1.0, height / 2.0, 2.0);
        let centre = Vec3::new(1.0, height / 2.0, 0.0);
        let as_a_box = onto_a_step(
            Collider::cuboid(half.x, half.y, half.z),
            Transform::from_position(centre),
        );
        for through in [2, 6, 3] {
            let mesh = cooked(block(centre - half, centre + half, Cut::Through(through)));
            let as_triangles = onto_a_step(mesh, Transform::IDENTITY);
            let (at, speed) = as_triangles[89];
            let (of_the_box, its_speed) = as_a_box[89];
            let told = format!(
                "an edge of {degrees} degrees, cut through {through}: the ball ends at {at} \
                 with {speed}, with a box at {of_the_box} with {its_speed}"
            );
            if degrees < 50.0 {
                // Over the edge and on, the same to a hundredth of a millimetre.
                assert!(at.x > 0.5 && speed.x > 0.5, "{told}");
                let apart = as_a_box.iter().zip(&as_triangles);
                let apart = apart.map(|(one, other)| (one.0 - other.0).length());
                assert!(apart.fold(0.0, f32::max) < 1.0e-5, "{told}");
            } else {
                // An edge of 57 degrees throws the ball back, a box as triangles. The
                // two differ by one step in when it lands: 12 mm on the way.
                assert!(speed.x < -0.5 && its_speed.x < -0.5, "{told}");
                assert!((at - of_the_box).length() < 0.02, "{told}");
            }
        }
    }
}

/// A ball of 0.3 m goes at 10 m/s along a floor past the end of a kerb of 105 mm, its
/// middle `beside` m beside the kerb, so that it meets the corner of the end. Returns its
/// velocity after half a second.
fn past_the_end_of_a_kerb(kerb: Collider, at: Transform, beside: f32) -> Vec3 {
    let mut app = app();
    let floor = (
        Transform::from_xyz(0.0, -0.5, 0.0),
        Collider::cuboid(20.0, 0.5, 20.0),
    );
    app.world_mut().spawn(floor);
    app.world_mut().spawn((at, kerb));
    steps(&mut app, 1);
    let ball = (
        Transform::from_xyz(-beside, 0.3, 1.5),
        RigidBodyType::Dynamic,
        Collider::sphere(0.3),
        Velocity::linear(Vec3::NEG_Z * 10.0),
    );
    let entity = app.world_mut().spawn(ball);
    steps(&mut app, 30);
    common::body(&app, entity).linvel()
}

#[test]
fn req_phys_047_the_corner_at_the_end_of_a_kerb_turns_a_wheel_as_that_of_a_box_does() {
    // At the corner of the end of a kerb three faces meet. With the seams of all three
    // through the corner (6), no triangle there knows all three: each knows its own face
    // and one more. With the seams past it, each of the three triangles there knows all
    // three. The ball is turned the same in both, as by a box.
    let (low, high) = (Vec3::new(0.0, 0.0, -10.0), Vec3::new(0.3, 0.105, 0.0));
    let half = (high - low) / 2.0;
    let cuts = [(Cut::Through(6), 3), (Cut::Past(6), 0)];
    for (cut, seams) in cuts {
        assert_eq!(seams_at(&block(low, high, cut), 6), seams, "{cut:?}");
    }
    for beside in [0.02_f32, 0.06, 0.1, 0.14, 0.18, 0.2, 0.22, 0.225] {
        let as_a_box = past_the_end_of_a_kerb(
            Collider::cuboid(half.x, half.y, half.z),
            Transform::from_position(low + half),
            beside,
        );
        // It is turned: it does not go on as it came.
        assert!(
            as_a_box.z > -7.5,
            "{beside} m beside: the box leaves {as_a_box}"
        );
        for (cut, _) in cuts {
            let kerb = cooked(block(low, high, cut));
            let met = past_the_end_of_a_kerb(kerb, Transform::IDENTITY, beside);
            let apart = (met - as_a_box).length();
            let told = format!(
                "{beside} m beside, cut {cut:?}: the box leaves the ball {as_a_box}, \
                 triangles {met}"
            );
            assert!(apart < 1.0e-3, "{told}");
        }
    }
}
