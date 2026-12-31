//! A closed mesh pushes only to its outer side (REQ-PHYS-049, issue #1751).

mod common;
mod wall;

use common::*;
use glam::{Quat, Vec3};
use vibe_core::Transform;
use vibe_physics::advanced::rapier3d::prelude::TriMeshFlags;
use vibe_physics::prelude::*;
use wall::{cooked, shell, through, tube, Mesh};

/// How long the wall below is, in m.
const LONG: u32 = 40;
/// How thick it is, in m.
const THICK: f32 = 0.55;

/// A straight wall along x from 0 to 40 m, a ring of four corners at every metre: 0.55 m
/// thick, 1.8 m high, its face at z = 0 looking to +z.
fn wall_without_ends() -> Mesh {
    let corners = [(0.0, -0.5), (-THICK, -0.5), (-THICK, 1.3), (0.0, 1.3)];
    let ring = |n: u32| corners.map(|(z, y)| Vec3::new(n as f32, y, z));
    let vertices = (0..=LONG).flat_map(ring).collect();
    let mut indices = Vec::new();
    for n in 0..LONG {
        for side in 0..4 {
            let (a, b) = (n * 4 + side, n * 4 + (side + 1) % 4);
            indices.extend([[a, b, a + 4], [b, b + 4, a + 4]]);
        }
    }
    (vertices, indices)
}

/// The same wall with a face at each end.
fn closed_wall() -> Mesh {
    let (vertices, mut indices) = wall_without_ends();
    let end = LONG * 4;
    indices.extend([[0, 2, 1], [0, 3, 2]]);
    indices.extend([[end, end + 1, end + 2], [end, end + 2, end + 3]]);
    (vertices, indices)
}

/// The shell of a car slides along the wall at 28 m/s, turned `into` degrees toward it and
/// pressed against it with half its weight, from 12 m before the end of the wall until it is
/// past it. Returns the most speed along the wall that it lost in six steps, in m/s.
fn lost_at_the_end(wall: Mesh, into: f32, from: f32) -> f32 {
    let mut app = app_without_gravity();
    app.world_mut().spawn((Transform::default(), cooked(wall)));
    steps(&mut app, 1);
    let (body, mass) = shell();
    // The nose of the shell is at -z of its body: turned to +x, and a little to the wall.
    let turn = Quat::from_rotation_y((-90.0_f32 + into).to_radians());
    let start = Vec3::new(LONG as f32 - 12.0 - from, -0.2, 1.16);
    let car = (
        Transform::from_position(start).with_rotation(turn),
        RigidBodyType::Dynamic,
        body,
        mass,
        Velocity::linear(Vec3::X * 28.0),
    );
    let car = app.world_mut().spawn(car);
    let press = ExternalForce::new(Vec3::NEG_Z * 7_000.0, Vec3::ZERO);
    app.world_mut().insert(car, press);
    let mut speeds = Vec::new();
    let mut nearest = f32::MAX;
    for _ in 0..45 {
        steps(&mut app, 1);
        speeds.push(along_the_wall(&app, car));
        let at = body_position(&app, car);
        if at.x < LONG as f32 - 2.5 {
            nearest = nearest.min(at.z);
        }
    }
    // Half of the shell is 1.1 m wide. Without the wall the press carries it to 0.9 m.
    assert!(
        (1.0..1.15).contains(&nearest),
        "it lies on the wall: {nearest}"
    );
    assert!(speeds.iter().all(|speed| speed.is_finite()), "{speeds:?}");
    let tail = body_position(&app, car).x - 2.2;
    assert!(tail > LONG as f32, "it is past the end: {tail}");
    let lost = speeds.windows(7).map(|part| part[0] - part[6]);
    lost.fold(0.0, f32::max)
}

/// The speed of a body along x, in m/s.
fn along_the_wall(app: &vibe_core::App, car: vibe_core::ecs::Entity) -> f32 {
    body(app, car).linvel().x
}

#[test]
fn req_phys_049_a_car_slides_past_the_free_end_of_a_closed_wall() {
    for into in [0.0_f32, 0.5, 1.5, 3.0] {
        for from in [0.0_f32, 0.11, 0.23, 0.37] {
            let open = lost_at_the_end(wall_without_ends(), into, from);
            let closed = lost_at_the_end(closed_wall(), into, from);
            println!("{into} degrees, {from} m: open {open:.2}, closed {closed:.2} m/s");
            assert!(
                closed < 1.0,
                "{into} degrees, {from} m: {closed} m/s, and {open} without the ends"
            );
        }
    }
}

/// The wall of REQ-PHYS-047 with a face at each end.
fn closed_tube() -> Mesh {
    let (vertices, mut indices) = tube(&[0, 1, 2, 3]);
    let end = 4 * 7;
    indices.extend([[0, 1, 2], [0, 2, 3]]);
    indices.extend([[end, end + 2, end + 1], [end, end + 3, end + 2]]);
    (vertices, indices)
}

/// Whether the library holds the mesh as one that pushes to both sides.
fn pushes_to_both_sides(mesh: Mesh) -> bool {
    let mut app = app_without_gravity();
    let wall = app.world_mut().spawn((Transform::default(), cooked(mesh)));
    steps(&mut app, 1);
    let mesh = collider(&app, wall).shape().as_trimesh();
    let mesh = mesh.expect("the triangles of the wall");
    let two_sided = TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED;
    mesh.flags().contains(two_sided)
}

#[test]
fn req_phys_049_only_a_closed_wall_has_one_side() {
    assert!(!pushes_to_both_sides(closed_wall()));
    assert!(!pushes_to_both_sides(closed_tube()));
    assert!(pushes_to_both_sides(wall_without_ends()));
    let (vertices, mut indices) = closed_wall();
    indices.pop();
    assert!(pushes_to_both_sides((vertices, indices)));
}

#[test]
fn req_phys_049_a_closed_wall_whose_corners_are_not_joined_has_one_side() {
    // As the file of a model has it: every triangle with corners of its own.
    let (vertices, indices) = closed_wall();
    let mut own: Vec<Vec3> = indices
        .iter()
        .flatten()
        .map(|&at| vertices[at as usize])
        .collect();
    let count = own.len() as u32 / 3;
    let indices: Vec<_> = (0..count).map(|n| [n * 3, n * 3 + 1, n * 3 + 2]).collect();
    assert!(!pushes_to_both_sides((own.clone(), indices.clone())));
    // Zero and the zero with a sign are one place.
    assert_eq!(own[0].x.to_bits(), 0.0_f32.to_bits());
    own[0].x = -0.0;
    assert!(!pushes_to_both_sides((own, indices)));
}

/// A ball of 0.1 m goes straight into the closed wall at `speed`, as in REQ-PHYS-047: its
/// middle under the top edge by 0.3 m to 1 mm, from four distances.
fn the_closed_wall_stops_a_ball(speed: f32, continuous: bool) {
    for from in [2.0_f32, 2.03, 2.11, 2.27] {
        for over in [-0.3_f32, -0.05, -0.01, -0.001] {
            let shot = (speed, from, over);
            let behind = through(closed_tube(), Collider::sphere(0.1), shot, continuous);
            let told = format!("continuous {continuous}, {shot:?}: {behind} m behind");
            assert!(behind < 0.0, "{told}");
        }
    }
}

#[test]
fn req_phys_049_a_closed_wall_stays_solid() {
    for speed in [10.0_f32, 20.0, 30.0, 45.0, 60.0] {
        the_closed_wall_stops_a_ball(speed, false);
        the_closed_wall_stops_a_ball(speed, true);
    }
    for speed in [15.0_f32, 30.0, 45.0] {
        let shell = Collider::cuboid(1.104, 0.546, 2.180_5);
        let behind = through(closed_tube(), shell, (speed, 5.0, 0.0), false);
        assert!(behind < -1.0, "the box at {speed} m/s: {behind} m behind");
    }
}

/// A slab of 20 by 20 m and half a metre thick, its top uneven by up to 0.3 m and at about
/// zero, closed at its four sides.
fn slab() -> Mesh {
    const SIDE: u32 = 11;
    let corner = |n: u32| {
        let (x, z) = (n % SIDE, n / SIDE % SIDE);
        let top = ((x * 7 + z * 13) % 4) as f32 * 0.1;
        let height = if n < SIDE * SIDE { top } else { -0.5 };
        Vec3::new(x as f32 * 2.0 - 10.0, height, z as f32 * 2.0 - 10.0)
    };
    let under = SIDE * SIDE;
    let vertices = (0..under * 2).map(corner).collect();
    let mut indices = Vec::new();
    for at in (0..under - SIDE).filter(|at| at % SIDE != SIDE - 1) {
        let (one, other) = ([at, at + SIDE, at + 1], [at + 1, at + SIDE, at + SIDE + 1]);
        let below = |[a, b, c]: [u32; 3]| [a + under, c + under, b + under];
        indices.extend([one, other, below(one), below(other)]);
    }
    let last = SIDE - 1;
    let mut side = |from: u32, to: u32| {
        indices.extend([[from, to, from + under], [to, to + under, from + under]]);
    };
    for n in 0..last {
        side(n, n + 1);
        side(last * SIDE + n + 1, last * SIDE + n);
        side((n + 1) * SIDE, n * SIDE);
        side(n * SIDE + last, (n + 1) * SIDE + last);
    }
    (vertices, indices)
}

#[test]
fn req_phys_049_a_closed_slab_carries_what_lies_on_it() {
    assert!(!pushes_to_both_sides(slab()));
    let mut app = app();
    app.world_mut()
        .spawn((Transform::default(), cooked(slab())));
    let place = |n: u32| Vec3::new((n % 5) as f32 * 3.0 - 6.0, 2.0, (n / 5) as f32 * 3.0 - 6.0);
    let shape = |n: u32| match n % 4 {
        0 => Collider::cuboid(0.4, 0.2, 0.6),
        1 => Collider::sphere(0.3),
        2 => Collider::capsule(0.3, 0.2),
        _ => Collider::cylinder(0.25, 0.4),
    };
    let bodies: Vec<_> = (0..25)
        .map(|n| {
            let pose = Transform::from_position(place(n))
                .with_rotation(Quat::from_rotation_x(n as f32 * 0.4));
            let body = (pose, RigidBodyType::Dynamic, shape(n));
            app.world_mut().spawn(body)
        })
        .collect();
    steps(&mut app, 240);
    let mut carried = 0;
    for (n, &entity) in bodies.iter().enumerate() {
        let at = body_position(&app, entity);
        assert!(
            at.is_finite() && at.y < 1.5,
            "body {n} has not fallen: {at}"
        );
        if at.x.abs() < 10.0 && at.z.abs() < 10.0 {
            assert!(at.y > 0.05, "body {n} is at {at}");
            carried += 1;
        }
    }
    assert!(carried >= 20, "the slab carries {carried} of 25");
}

/// Where a ball that starts at a place with a speed is after half a second, with a mesh at
/// the origin and without gravity.
fn ball_after(mesh: Mesh, from: Vec3, velocity: Vec3) -> Vec3 {
    let mut app = app_without_gravity();
    app.world_mut().spawn((Transform::default(), cooked(mesh)));
    steps(&mut app, 1);
    let ball = (
        Transform::from_position(from),
        RigidBodyType::Dynamic,
        Collider::sphere(0.3),
        Velocity::linear(velocity),
    );
    let ball = app.world_mut().spawn(ball);
    steps(&mut app, 30);
    body_position(&app, ball)
}

#[test]
fn req_phys_049_an_open_sheet_stops_a_body_from_both_sides() {
    let corners = [(-5.0, -5.0), (-5.0, 5.0), (5.0, 5.0), (5.0, -5.0)];
    let vertices = corners.map(|(x, z)| Vec3::new(x, 0.0, z)).to_vec();
    let sheet = (vertices, vec![[0, 1, 2], [0, 2, 3]]);
    let above = ball_after(sheet.clone(), Vec3::new(1.0, 1.5, 0.5), Vec3::NEG_Y * 10.0);
    assert!(above.y > 0.2, "from above: {above}");
    let below = ball_after(sheet, Vec3::new(1.0, -1.5, 0.5), Vec3::Y * 10.0);
    assert!(below.y < -0.2, "from below: {below}");
}

#[test]
fn req_phys_049_a_closed_mesh_holds_nothing_inside_and_an_inverted_one_does() {
    let room = |is_inverted: bool| {
        let (vertices, indices) = slab();
        let tall = |at: Vec3| Vec3::new(at.x, if at.y < -0.4 { -5.0 } else { 0.0 }, at.z);
        let vertices = vertices.into_iter().map(tall).collect();
        let turn = |[a, b, c]: [u32; 3]| if is_inverted { [a, c, b] } else { [a, b, c] };
        (vertices, indices.into_iter().map(turn).collect())
    };
    let (from, velocity) = (Vec3::new(1.0, -2.5, 0.5), Vec3::Y * 10.0);
    let out = ball_after(room(false), from, velocity);
    assert!(out.y > 1.0, "faces that look out: {out}");
    let held = ball_after(room(true), from, velocity);
    assert!(held.y < -0.2, "faces that look in: {held}");
}
