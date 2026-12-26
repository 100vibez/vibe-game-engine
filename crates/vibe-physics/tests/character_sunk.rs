//! A character that starts deep in the ground comes out of it (REQ-PHYS-022, criterion 4;
//! issue #1418).

mod character;
mod common;

use character::{on_ramp, place, ramp, state, SKIN};
use common::{app as new_app, steps};
use glam::Vec3;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// How far from its skin a character may rest: the band of 0.1 mm inside which the controller
/// does not move it, and 2 µm for the rounding of the measure.
const BAND: f32 = 1.02e-4;

/// Puts a character at `at`, gives it 80 steps to come out, and checks that it is grounded and
/// still in the next eight. Gives its place, or what is wrong.
fn comes_out(app: &mut App, collider: Collider, at: Vec3) -> Result<Vec3, String> {
    // The first step of a world does not see its colliders yet.
    steps(app, 1);
    let walker = app.world_mut().spawn((
        Transform::from_position(at),
        RigidBodyType::KinematicPositionBased,
        collider,
        CharacterController::default(),
        CharacterMotion::default(),
    ));
    steps(app, 80);
    let path = character::track(app, walker, 8);
    let (rests, is_grounded) = (place(app, walker), state(app, walker).grounded);
    app.world_mut().despawn(walker);
    let is_still = path.iter().all(|place| *place == path[0]);
    if is_grounded && is_still {
        return Ok(rests);
    }
    Err(format!(
        "at {rests}, grounded {is_grounded}, still {is_still}"
    ))
}

/// A box whose corners are near.
fn small_box(app: &mut App) {
    character::block(app, Vec3::new(0.0, -2.0, 0.0), Vec3::new(3.0, 2.0, 3.0));
}

/// A box that is measured by pieces of its sides.
fn large_box(app: &mut App) {
    character::block(app, Vec3::new(0.0, -2.0, 0.0), Vec3::new(50.0, 2.0, 50.0));
}

/// Two triangles of 16 m.
fn mesh(app: &mut App) {
    let corners = [(-8.0, -8.0), (8.0, -8.0), (8.0, 8.0), (-8.0, 8.0)];
    let vertices = corners.map(|(x, z)| Vec3::new(x, 0.0, z)).to_vec();
    let indices = vec![[0, 2, 1], [0, 3, 2]];
    let shape = ColliderShape::TriMesh { vertices, indices };
    app.world_mut().spawn((
        Transform::IDENTITY,
        RigidBodyType::Static,
        Collider::new(shape),
    ));
}

/// Checks that a shape, whose bottom is `bottom` under its centre, comes to its rest from each
/// of `depths` under it.
fn come_out(
    make: fn(&mut App),
    (shape, collider, bottom): (&str, Collider, f32),
    depths: &[f32],
) -> Vec<String> {
    let mut app = new_app();
    make(&mut app);
    let rest = bottom + SKIN;
    let wrong = depths.iter().filter_map(|depth| {
        let at = Vec3::new(0.3, rest - depth, 0.2);
        let problem = match comes_out(&mut app, collider.clone(), at) {
            Ok(place) if (place.y - rest).abs() <= BAND => return None,
            Ok(place) => format!("rests at {place}"),
            Err(problem) => problem,
        };
        Some(format!("a {shape} from {depth} m: {problem}"))
    });
    wrong.collect()
}

fn capsule() -> (&'static str, Collider, f32) {
    ("capsule", Collider::capsule(0.6, 0.3), 0.9)
}

fn ball() -> (&'static str, Collider, f32) {
    ("ball", Collider::sphere(0.4), 0.4)
}

// Down to about its radius a round shape is out after one step. From a little deeper the ground
// is over the middle of its round bottom, and it comes up by a skin in a step; it must not stop
// where the two meet.
#[test]
fn req_phys_022_a_round_character_deep_in_a_box_comes_out() {
    for make in [small_box, large_box] {
        let mut wrong = come_out(make, capsule(), &[0.2, 0.31, 0.32, 0.33, 0.35, 0.5, 0.92]);
        // From 0.42 m the centre of the ball is in the box, and it touches no side of it.
        wrong.extend(come_out(make, ball(), &[0.3, 0.41, 0.42, 0.43, 0.5, 0.9]));
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}

// A mesh has no inside: from half a metre on nothing tells that the character is under it.
#[test]
fn req_phys_022_a_round_character_deep_in_a_mesh_comes_out() {
    let mut wrong = come_out(mesh, capsule(), &[0.2, 0.31, 0.32, 0.33, 0.35]);
    wrong.extend(come_out(mesh, ball(), &[0.3, 0.41, 0.42, 0.43]));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn req_phys_022_a_capsule_deep_in_a_ramp_comes_out() {
    let mut app = new_app();
    ramp(&mut app, 30.0);
    let rest = on_ramp(30.0, 3.0);
    let normal = Vec3::new(-0.5, f32::sqrt(0.75), 0.0);
    for depth in [0.1, 0.27, 0.3, 0.35, 0.5, 0.92] {
        let (_, collider, _) = capsule();
        let place = comes_out(&mut app, collider, rest - Vec3::Y * depth);
        let place = place.unwrap_or_else(|problem| panic!("from {depth} m: {problem}"));
        // It may come out along the ramp too.
        let off = (place - rest).dot(normal);
        assert!(off.abs() <= BAND, "from {depth} m: {off} m off its skin");
    }
}
