//! A wall beside a wheel is not its ground, and it hides no ground from the wheel
//! (REQ-PHYS-042, criterion 14; issue #1712).

mod common;
mod kart;

use common::*;
use glam::Vec3;
use kart::*;
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// A wall of triangles in the plane x = 0.85 m, from the road up to 2 m and 40 m long: cells
/// of one metre, two triangles each. The diagonal of a cell passes every height of a wheel.
/// With `step`, the same mesh also holds a level square 0.105 m over the road, from the wall
/// to x = -0.85 m and from z = -0.08 to -4.08 m: a step that the front wheels stand before.
fn wall_of_triangles(step: bool) -> Collider {
    let (along, up) = (40_u32, 2_u32);
    let mut vertices = Vec::new();
    for row in 0..=up {
        for column in 0..=along {
            vertices.push(Vec3::new(0.85, row as f32, 10.0 - column as f32));
        }
    }
    let mut indices = Vec::new();
    for row in 0..up {
        for column in 0..along {
            let near = row * (along + 1) + column;
            let far = near + along + 1;
            indices.push([near, near + 1, far + 1]);
            indices.push([near, far + 1, far]);
        }
    }
    if step {
        let first = vertices.len() as u32;
        let corners = [(-0.85, -0.08), (0.85, -0.08), (0.85, -4.08), (-0.85, -4.08)];
        vertices.extend(corners.map(|(x, z)| Vec3::new(x, 0.105, z)));
        indices.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
    }
    Collider::new(ColliderShape::TriMesh { vertices, indices })
}

/// The same wall as one box.
fn wall_as_a_box() -> Collider {
    Collider::cuboid(1.0, 1.0, 20.0).with_local_pose(Vec3::new(1.85, 1.0, -10.0), Vec3::ZERO)
}

/// A kart whose wheels stand 0.1 m further out: the tyres on the right reach to x = 1.01 and
/// 1.03 m, and the shell still ends at 0.8 m.
fn wide() -> Vehicle {
    let mut tune = tune();
    for wheel in &mut tune.wheels {
        wheel.centre.x += 0.1 * wheel.centre.x.signum();
    }
    tune
}

/// What a kart did beside a wall.
#[derive(Debug)]
struct Seen {
    /// The largest load of a wheel, in N.
    most: f32,
    /// The least load of a wheel after the first half second, in N.
    least: f32,
    /// The least height of the normal of the ground of a wheel.
    upright: f32,
    /// How far the body rose and how far it fell, in m.
    height: (f32, f32),
    /// In how many of the steps all four wheels stood on the road.
    on_the_road: u32,
}

/// A kart with `tune` rolls for `count` steps at `speed` along a wall that stands at
/// x = 0.85 m, on a road.
fn beside_a_wall(wall: Collider, tune: Vehicle, speed: f32, count: u32) -> Seen {
    let mut app = app();
    let road = road(&mut app, Vec3::ZERO);
    app.world_mut().spawn((Transform::IDENTITY, wall));
    steps(&mut app, 1);
    let entity = kart_with(&mut app, Transform::from_xyz(0.0, 0.0, 0.6), tune);
    let forward = Velocity::linear(Vec3::NEG_Z * speed);
    app.world_mut().insert(entity, forward);
    let mut seen = Seen {
        most: 0.0,
        least: f32::MAX,
        upright: 1.0,
        height: (0.0, 0.0),
        on_the_road: 0,
    };
    for step in 0..count {
        steps(&mut app, 1);
        let wheels = &state(&app, entity).wheels;
        for wheel in wheels {
            seen.most = seen.most.max(wheel.load);
            if step >= 30 {
                seen.least = seen.least.min(wheel.load);
            }
            if wheel.ground.is_some() {
                seen.upright = seen.upright.min(wheel.normal.y);
            }
        }
        if wheels.iter().all(|wheel| wheel.ground == Some(road)) {
            seen.on_the_road += 1;
        }
        let height = body_position(&app, entity).y;
        seen.height = (seen.height.0.max(height), seen.height.1.min(height));
    }
    seen
}

#[test]
fn req_phys_042_a_wall_of_triangles_beside_a_wheel_is_not_its_ground() {
    // The tyres on the right are 0.16 and 0.18 m deep in the wall; the shell does not touch.
    for speed in [0.0, 3.0, 10.0] {
        let walls = [
            ("a box", wall_as_a_box()),
            ("triangles", wall_of_triangles(false)),
        ];
        for (name, wall) in walls {
            let seen = beside_a_wall(wall, wide(), speed, 120);
            let told = format!("{name} at {speed} m/s: {seen:?}");
            assert!(seen.most < 1.5 * REST_LOAD, "{told}");
            assert!(seen.upright > 0.9999, "{told}");
            // The wheels stand on the road in every step and carry the kart: without this
            // the test would pass with its wheels in the air.
            assert_eq!(seen.on_the_road, 120, "{told}");
            assert!(seen.least > 0.8 * REST_LOAD, "{told}");
            assert!(seen.height.0 < 2.0e-3 && seen.height.1 > -5.0e-3, "{told}");
        }
    }
}

#[test]
fn req_phys_042_a_wheel_that_only_touches_a_wall_stands_on_the_road() {
    // The tyre of the front wheel on the right ends in the plane of the wall, and a little
    // before it and behind it.
    for reach in [0.849_f32, 0.85, 0.851] {
        let mut tune = tune();
        tune.wheels[1].centre.x = reach;
        let seen = beside_a_wall(wall_of_triangles(false), tune, 3.0, 50);
        let told = format!("the wheel at x = {reach}: {seen:?}");
        assert!(seen.most < 1.5 * REST_LOAD, "{told}");
        assert_eq!(seen.on_the_road, 50, "{told}");
        assert!(seen.height.0 < 2.0e-3, "{told}");
    }
}

/// The loads of the two front wheels and what they stand on, in the first step of a wide
/// kart whose front wheels stand before a step of 0.105 m, with a wall beside it or none.
fn before_a_step(solids: Vec<Collider>) -> ([f32; 2], [Option<Entity>; 2], Vec<Entity>) {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let spawn =
        |app: &mut App, solid: Collider| app.world_mut().spawn((Transform::IDENTITY, solid));
    let solids: Vec<Entity> = solids
        .into_iter()
        .map(|solid| spawn(&mut app, solid))
        .collect();
    steps(&mut app, 1);
    let entity = kart_with(&mut app, Transform::from_xyz(0.0, 0.0, 0.6), wide());
    let forward = Velocity::linear(Vec3::NEG_Z * 3.0);
    app.world_mut().insert(entity, forward);
    steps(&mut app, 1);
    let wheels = &state(&app, entity).wheels;
    let front = [&wheels[0], &wheels[1]];
    (
        front.map(|wheel| wheel.load),
        front.map(|wheel| wheel.ground),
        solids,
    )
}

#[test]
fn req_phys_042_a_wall_beside_a_wheel_hides_no_step_from_it() {
    let step = || {
        let at = Vec3::new(0.0, 0.0525, -20.08);
        Collider::cuboid(3.0, 0.0525, 20.0).with_local_pose(at, Vec3::ZERO)
    };
    // Without a wall both front wheels stand on the edge of the step.
    let (alone, on, solids) = before_a_step(vec![step()]);
    assert_eq!(on, [Some(solids[0]); 2], "without a wall: {alone:?}");
    assert!((alone[0] - alone[1]).abs() < 0.02 * alone[0], "{alone:?}");
    // A wall of its own beside the wheel on the right, as a box and as triangles.
    for (name, wall) in [
        ("a box", wall_as_a_box()),
        ("triangles", wall_of_triangles(false)),
    ] {
        let (loads, on, solids) = before_a_step(vec![wall, step()]);
        let told = format!("the wall as {name}: {loads:?} N, without it {alone:?} N");
        assert_eq!(on, [Some(solids[1]); 2], "{told}");
        assert!((loads[1] - alone[1]).abs() < 0.05 * alone[1], "{told}");
    }
    // Wall and step in one mesh.
    let (loads, on, solids) = before_a_step(vec![wall_of_triangles(true)]);
    let told = format!("one mesh: {loads:?} N, without a wall {alone:?} N");
    assert_eq!(on, [Some(solids[0]); 2], "{told}");
    assert!((loads[1] - alone[1]).abs() < 0.05 * alone[1], "{told}");
    assert!((loads[0] - loads[1]).abs() < 0.05 * loads[0], "{told}");
}

/// What the front wheel on the left stands on, and its normal, when the kart stands with
/// the middle of its front tyres `before` the edge of a step of 0.105 m, in m.
fn at_the_edge_of_a_step(step: Collider, before: f32) -> (bool, Vec3) {
    let mut app = app();
    road(&mut app, Vec3::ZERO);
    let step = app.world_mut().spawn((Transform::IDENTITY, step));
    steps(&mut app, 1);
    let entity = kart(&mut app, Vec3::new(0.0, 0.0, 0.52 + before));
    steps(&mut app, 1);
    let wheel = &state(&app, entity).wheels[0];
    (wheel.ground == Some(step), wheel.normal)
}

#[test]
fn req_phys_042_a_tyre_takes_the_edge_of_a_step_from_49_degrees_on() {
    // A step of 105 mm under a tyre of 0.3 m: the edge is higher under the tyre than the
    // road from where the direction from the edge to the middle of the tyre is 49.5 degrees
    // from upright. That is ground, under the 57 degrees from which the load fades, so the
    // edge carries the tyre from there on, for a box as for a mesh whose top is triangles.
    //
    // This pins what a wheel did before issue #1712. A box is judged by that direction
    // alone. Were it judged by the nearer of its two faces at the edge, the edge would
    // carry the tyre only from 45 degrees on, and the wheel would jump 17 mm there.
    let a_box = || {
        let at = Vec3::new(0.0, 0.0525, -20.08);
        Collider::cuboid(3.0, 0.0525, 20.0).with_local_pose(at, Vec3::ZERO)
    };
    for (name, step) in [("a box", a_box()), ("triangles", wall_of_triangles(true))] {
        // 0.22 m before the edge the direction is 47.2 degrees from upright.
        let (on_the_step, normal) = at_the_edge_of_a_step(step, 0.22);
        assert!(
            on_the_step,
            "{name}: the edge at 47 degrees carries the tyre"
        );
        assert!((normal.y - 0.6799).abs() < 2.0e-3, "{name}: {normal}");
        assert!(normal.z > 0.73, "{name}: {normal}");
    }
    for (name, step) in [("a box", a_box()), ("triangles", wall_of_triangles(true))] {
        // 0.24 m before it, at 53.1 degrees, the edge is lower than the road under the tyre.
        let (on_the_step, normal) = at_the_edge_of_a_step(step, 0.24);
        assert!(!on_the_step && normal.y > 0.9999, "{name}: {normal}");
    }
}

/// A strip of triangles 40 m long in the plane x = 0.85 m, between two heights: its front
/// looks toward the kart (-x) or away from it.
fn strip(low: f32, high: f32, toward_the_kart: bool) -> Collider {
    let mut vertices = Vec::new();
    for column in 0..=40 {
        let z = 10.0 - column as f32;
        vertices.extend([Vec3::new(0.85, low, z), Vec3::new(0.85, high, z)]);
    }
    let mut indices = Vec::new();
    for column in 0..40 {
        let near = 2 * column;
        let cell = [[near, near + 1, near + 3], [near, near + 3, near + 2]];
        indices.extend(cell.map(|[a, b, c]| {
            if toward_the_kart {
                [a, b, c]
            } else {
                [a, c, b]
            }
        }));
    }
    Collider::new(ColliderShape::TriMesh { vertices, indices })
}

#[test]
fn req_phys_042_the_top_edge_of_a_low_wall_beside_a_wheel_is_not_its_ground() {
    // The wall is 0.12 m high. The balls of the wheels on the right are in its top edge, and
    // the direction from that edge to their middles leans up by more than 50 degrees, like
    // ground. The face of the wall is upright, whichever way it looks.
    for toward_the_kart in [true, false] {
        let seen = beside_a_wall(strip(0.0, 0.12, toward_the_kart), wide(), 3.0, 60);
        let told = format!("front toward the kart {toward_the_kart}: {seen:?}");
        assert!(seen.most < 1.5 * REST_LOAD, "{told}");
        assert_eq!(seen.on_the_road, 60, "{told}");
        assert!(seen.height.0 < 2.0e-3, "{told}");
    }
}

/// A kerb 0.12 m high and 0.3 m wide whose side is in the plane x = 0.85 m: one box, or a
/// closed mesh of triangles with the same faces.
fn kerb(of_triangles: bool) -> Collider {
    if !of_triangles {
        let at = Vec3::new(1.0, 0.06, -10.0);
        return Collider::cuboid(0.15, 0.06, 20.0).with_local_pose(at, Vec3::ZERO);
    }
    let corner = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let ring = |z: f32| {
        [
            corner(0.85, 0.0, z),
            corner(0.85, 0.12, z),
            corner(1.15, 0.12, z),
            corner(1.15, 0.0, z),
        ]
    };
    let vertices = [ring(10.0), ring(-30.0)].concat();
    // The side toward the kart, the top, the far side and the two ends, fronts outward.
    let quads = [
        [0, 4, 5, 1],
        [1, 5, 6, 2],
        [2, 6, 7, 3],
        [3, 2, 1, 0],
        [4, 7, 6, 5],
    ];
    let indices = quads
        .into_iter()
        .flat_map(|[a, b, c, d]| [[a, c, b], [a, d, c]])
        .collect();
    Collider::new(ColliderShape::TriMesh { vertices, indices })
}

#[test]
fn req_phys_042_the_edge_of_a_kerb_under_a_tyre_carries_it_as_a_box_does() {
    // The tyres on the right hang over the edge of the kerb, and the direction from the edge
    // to their middles is 26 degrees from upright: ground. The kerb has a top, and the top
    // carries them, the same whether the kerb is a box or triangles.
    let on = |of_triangles: bool| {
        let mut app = app();
        road(&mut app, Vec3::ZERO);
        let solid = app
            .world_mut()
            .spawn((Transform::IDENTITY, kerb(of_triangles)));
        steps(&mut app, 1);
        let entity = kart_with(&mut app, Transform::from_xyz(0.0, 0.0, 0.6), wide());
        steps(&mut app, 1);
        let wheels = &state(&app, entity).wheels;
        let right = [&wheels[1], &wheels[3]];
        assert_eq!(right.map(|wheel| wheel.ground), [Some(solid); 2]);
        right.map(|wheel| (wheel.load, wheel.travel, wheel.normal))
    };
    let (box_, triangles) = (on(false), on(true));
    for ((load, travel, normal), (other, sunk, leaning)) in box_.into_iter().zip(triangles) {
        assert!(load > 2.0 * REST_LOAD, "the kerb lifts the wheel: {load} N");
        assert!((load - other).abs() < 0.01 * load, "{load} N and {other} N");
        assert!((travel - sunk).abs() < 1.0e-4, "{travel} m and {sunk} m");
        assert!(normal.distance(leaning) < 1.0e-3, "{normal} and {leaning}");
    }
}

#[test]
fn req_phys_042_a_face_seen_from_behind_carries_no_wheel() {
    // A level strip 0.5 m over the road, over the wheels on the right and beside the shell:
    // the balls start in it from below. Its front looks up, away from the wheels.
    let over = |front_up: bool| {
        let corners = [(0.82, 10.0), (1.3, 10.0), (1.3, -30.0), (0.82, -30.0)];
        let vertices = corners.map(|(x, z)| Vec3::new(x, 0.5, z)).to_vec();
        let indices = if front_up {
            vec![[0, 1, 2], [0, 2, 3]]
        } else {
            vec![[0, 2, 1], [0, 3, 2]]
        };
        Collider::new(ColliderShape::TriMesh { vertices, indices })
    };
    for front_up in [true, false] {
        let seen = beside_a_wall(over(front_up), wide(), 3.0, 60);
        let told = format!("a strip over the wheels, front up {front_up}: {seen:?}");
        assert!(seen.most < 1.5 * REST_LOAD, "{told}");
        assert_eq!(seen.on_the_road, 60, "{told}");
        assert!(seen.height.0 < 2.0e-3 && seen.height.1 > -5.0e-3, "{told}");
    }
}

/// The largest load of a wheel in the first step of a kart whose wheels on the right touch
/// ground that is tilted by `degrees` against the kart, at their place of rest.
fn load_on_a_tilt(degrees: f32) -> f32 {
    let mut app = app();
    let turn = degrees.to_radians();
    // The face goes through the point of the ball that is nearest to it.
    let normal = Vec3::new(-turn.sin(), turn.cos(), 0.0);
    let touched = Vec3::new(0.61, 0.3, 0.0) - normal * 0.3;
    tilted_road(&mut app, touched, glam::Quat::from_rotation_z(turn));
    steps(&mut app, 1);
    let entity = kart(&mut app, Vec3::ZERO);
    steps(&mut app, 1);
    let wheels = &state(&app, entity).wheels;
    wheels.iter().fold(0.0, |most, wheel| most.max(wheel.load))
}

#[test]
fn req_phys_042_the_load_of_a_wheel_fades_before_the_steepest_ground() {
    // The steepest ground of the kart is 60 degrees. Up to 57 a wheel has its whole load.
    let whole = load_on_a_tilt(57.0);
    assert!(whole > REST_LOAD, "at 57 degrees {whole} N");
    let before = load_on_a_tilt(56.0);
    assert!(
        (before - whole).abs() < 0.03 * whole,
        "{before} N and {whole} N"
    );
    // Half way through the last three degrees it has about half of it.
    let half = load_on_a_tilt(58.5);
    assert!(
        (half - 0.5 * whole).abs() < 0.1 * whole,
        "{half} N of {whole}"
    );
    // Just under the limit and just over it there is next to nothing either way: a face
    // that rounding takes in one step and refuses in the next does not shake the kart.
    for degrees in [59.9, 59.99, 60.0, 60.01, 60.1] {
        let load = load_on_a_tilt(degrees);
        assert!(
            load < 0.05 * whole,
            "at {degrees} degrees {load} N of {whole}"
        );
    }
}

#[test]
fn req_phys_042_tyres_that_begin_in_level_triangles_stand_upright_on_them() {
    // Level ground of triangles in cells of 1 m, and a kart that begins 80 mm in it: at the
    // end of their bump the tyres are 15 mm in the ground already, each in several
    // triangles at once. The triangle under the middle of a tyre is the one that it is
    // deepest in, and that one is its ground, not the edge of a triangle beside it.
    let mut vertices = Vec::new();
    for row in 0..=40 {
        for column in 0..=4 {
            vertices.push(Vec3::new(column as f32 - 2.0, 0.0, 10.0 - row as f32));
        }
    }
    let mut indices = Vec::new();
    for row in 0..40_u32 {
        for column in 0..4_u32 {
            let near = row * 5 + column;
            let far = near + 5;
            indices.extend([[near, near + 1, far + 1], [near, far + 1, far]]);
        }
    }
    // The kart begins at several places, so that its tyres lie over the lines of the cells
    // in several ways.
    for (x, z) in [
        (0.0, 0.6),
        (0.3, 0.6),
        (0.37, 0.25),
        (-0.45, 0.9),
        (0.2, 0.05),
    ] {
        let mut app = app();
        let ground = Collider::new(ColliderShape::TriMesh {
            vertices: vertices.clone(),
            indices: indices.clone(),
        });
        let ground = app.world_mut().spawn((Transform::IDENTITY, ground));
        steps(&mut app, 1);
        let entity = kart_at_speed(&mut app, Vec3::new(x, -0.08, z), 3.0);
        for step in 0..60 {
            steps(&mut app, 1);
            for wheel in &state(&app, entity).wheels {
                let told = format!("from ({x}, {z}), step {step}: {}", wheel.normal);
                assert!(step > 0 || wheel.ground == Some(ground), "{told}");
                assert!(wheel.ground.is_none() || wheel.normal.y > 0.9999, "{told}");
            }
        }
        let at = body_position(&app, entity);
        assert!((at.x - x).abs() < 1.0e-3, "the kart went to the side: {at}");
    }
}
