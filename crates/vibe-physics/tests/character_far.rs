//! A character stands still on ground with far corners that is not level (REQ-PHYS-022,
//! criterion 4; issue #1418).

mod character;
mod common;

use character::SKIN;
use common::{app as new_app, steps};
use glam::{Quat, Vec3};
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// How far from its skin a character may rest: the band inside which the controller does not
/// move it.
const BAND: f32 = 1.0e-4;

/// The shapes a character is tried with.
fn shapes() -> [(&'static str, Collider); 4] {
    [
        ("capsule", Collider::capsule(0.6, 0.3)),
        ("ball", Collider::sphere(0.4)),
        ("box", Collider::cuboid(0.3, 0.9, 0.3)),
        ("cylinder", Collider::cylinder(0.9, 0.3)),
    ]
}

/// How far the lowest point of a shape of [`shapes`] is from its centre, against the normal of
/// a plane that leans about Z.
fn depth(shape: &str, normal: Vec3) -> f32 {
    match shape {
        "capsule" => 0.6 * normal.y + 0.3,
        "ball" => 0.4,
        _ => 0.9 * normal.y + 0.3 * normal.x.abs(),
    }
}

/// Where a ground is: the point of its top that the characters stand around, in the world, and
/// how far that point is out from the middle of the ground, as a part of the way to a corner.
#[derive(Clone, Copy)]
struct Spot {
    at: Vec3,
    out: f32,
}

const NEAR: Spot = Spot {
    at: Vec3::ZERO,
    out: 0.0,
};
/// Far from the origin of the world and from the middle of the ground.
const FAR: Spot = Spot {
    at: Vec3::new(300.0, 40.0, -250.0),
    out: 0.7,
};

/// A ground of `half` metres to each side that leans by `turn`.
type Make = fn(&mut App, f32, Quat, Spot);

/// Triangles between `corners` in the plane, times `half`, that lean by `turn`.
fn triangles(
    app: &mut App,
    (corners, indices): (&[(f32, f32)], Vec<[u32; 3]>),
    (half, turn, spot): (f32, Quat, Spot),
) {
    let corner = |(x, z): (f32, f32)| Vec3::new(x, 0.0, z) * half;
    let middle = corner(corners[0]) * spot.out;
    let vertices = corners.iter().map(|&at| turn * corner(at)).collect();
    let shape = ColliderShape::TriMesh { vertices, indices };
    let place = Transform::from_position(spot.at - turn * middle);
    app.world_mut()
        .spawn((place, RigidBodyType::Static, Collider::new(shape)));
}

/// One triangle with the spot in its inside.
fn triangle(app: &mut App, half: f32, turn: Quat, spot: Spot) {
    let corners = [(-1.0, -0.75), (0.0, 1.1), (1.0, -0.75)];
    triangles(app, (&corners, vec![[0, 1, 2]]), (half, turn, spot));
}

/// Two triangles in one plane, with the spot on the side that they share.
fn seam(app: &mut App, half: f32, turn: Quat, spot: Spot) {
    let corners = [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)];
    let indices = vec![[0, 1, 2], [1, 0, 3]];
    triangles(app, (&corners, indices), (half, turn, spot));
}

/// One triangle with the spot on one of its sides. The rest is on the side of -X, so the side is
/// its upper end.
fn rim(app: &mut App, half: f32, turn: Quat, spot: Spot) {
    let corners = [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0)];
    triangles(app, (&corners, vec![[0, 1, 2]]), (half, turn, spot));
}

/// A box a metre thick with the spot on its top.
fn slab(app: &mut App, half: f32, turn: Quat, spot: Spot) {
    let middle = Vec3::new(half, 0.0, half) * spot.out + Vec3::Y * 0.5;
    let place = Transform::from_position(spot.at - turn * middle).with_rotation(turn);
    let ground = (place, RigidBodyType::Static);
    app.world_mut()
        .spawn((ground, Collider::cuboid(half, 0.5, half)));
}

/// How far characters moved and were off, at the most, in metres.
#[derive(Default)]
struct Worst {
    /// From the first of eight steps after a character settled.
    moved: f32,
    /// From its skin over the plane of the ground, along Y.
    off: f32,
    /// How many were not grounded.
    fell: usize,
}

/// Puts a character of a shape at 40 places around a spot, one after the other.
fn stand(app: &mut App, (shape, collider): &(&str, Collider), turn: Quat, spot: Spot) -> Worst {
    let normal = turn * Vec3::Y;
    let mut worst = Worst::default();
    for index in 0..40 {
        // The fifth of each eight stands on the spot itself along X.
        let (i, j) = ((index % 8) as f32, (index / 8) as f32);
        let (x, z) = (0.0337 * (i - 4.0), -0.08 + 0.0371 * j);
        let over = Vec3::new(x, 1.3 - x * normal.x / normal.y, z);
        let walker = app.world_mut().spawn((
            Transform::from_position(spot.at + over),
            RigidBodyType::KinematicPositionBased,
            collider.clone(),
            CharacterController::default(),
            CharacterMotion::default(),
        ));
        steps(app, 60);
        let path = character::track(app, walker, 8);
        let is_grounded = character::state(app, walker).grounded;
        app.world_mut().despawn(walker);
        let moved = path.iter().map(|place| place.distance(path[0]));
        worst.moved = moved.fold(worst.moved, f32::max);
        let rest = (depth(shape, normal) + SKIN) / normal.y;
        let off = (path[0] - spot.at).dot(normal) / normal.y - rest;
        worst.off = worst.off.max(off.abs());
        worst.fell += usize::from(!is_grounded);
    }
    worst
}

/// Checks that no character moves on a kind of ground, of a size and of each tilt, that each is
/// grounded, and where `is_flat`, that it rests at its skin.
fn stands_still_on((make, spot, is_flat): (Make, Spot, bool), half: f32) {
    // The spacing of `f32` at the place, along each of the axes that a slope has a part of.
    let margin = 2.0e-6 + f32::EPSILON * spot.at.abs().element_sum();
    let mut wrong = Vec::new();
    for tilt in [0.6, 10.0, 30.0] {
        let mut app = new_app();
        let turn = Quat::from_rotation_z(f32::to_radians(tilt));
        make(&mut app, half, turn, spot);
        for shape in &shapes() {
            let Worst { moved, off, fell } = stand(&mut app, shape, turn, spot);
            if moved > 0.0 || fell > 0 || (is_flat && off > BAND + margin) {
                let (moved, off) = (moved * 1000.0, off * 1000.0);
                let name = shape.0;
                wrong.push(format!(
                    "a {name} on {half} m at {tilt}°: moved {moved:.4} mm, {off:.4} mm off its \
                     skin, {fell} not grounded"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// One test for each size of a kind of ground. Without optimisation the three together take half
/// of the time that a test may take.
macro_rules! stands_still {
    ($($name:ident: $ground:expr;)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn of_20_m() {
                stands_still_on($ground, 10.0);
            }

            #[test]
            fn of_80_m() {
                stands_still_on($ground, 40.0);
            }

            #[test]
            fn of_400_m() {
                stands_still_on($ground, 200.0);
            }
        }
    )*};
}

stands_still! {
    req_phys_022_a_character_stands_still_on_a_large_triangle_that_is_not_level: (triangle, NEAR, true);
    req_phys_022_a_character_stands_still_on_a_large_box_that_is_not_level: (slab, NEAR, true);
    req_phys_022_a_character_stands_still_on_a_large_triangle_far_from_the_origin: (triangle, FAR, true);
    req_phys_022_a_character_stands_still_on_a_large_box_far_from_the_origin: (slab, FAR, true);
    req_phys_022_a_character_stands_still_on_the_seam_of_two_large_triangles: (seam, NEAR, true);
    req_phys_022_a_character_stands_still_at_the_rim_of_a_large_triangle: (rim, NEAR, false);
}

/// The half width of the deck of the tests of a graze. Its top is at 0.1 m.
const DECK: f32 = 1.0;

/// Puts a character that stood on a deck beside it, `past` metres further out than where its
/// skin touches the side of the deck and `down` metres lower, and takes one step. Gives how far
/// it went down and its state.
fn graze(app: &mut App, collider: &Collider, past: f32, down: f32) -> (f32, CharacterState) {
    let stands = Vec3::Y * (0.1 + 0.9 + SKIN);
    let walker = app.world_mut().spawn((
        Transform::from_position(stands),
        RigidBodyType::KinematicPositionBased,
        collider.clone(),
        CharacterController::default(),
        CharacterMotion::default(),
    ));
    steps(app, 10);
    assert!(character::state(app, walker).grounded);
    let at = stands + Vec3::new(DECK + 0.3 + SKIN + past, -down, 0.0);
    let place = app.world_mut().get_mut::<Transform>(walker);
    place.expect("a character").position = at;
    steps(app, 1);
    let found = (
        at.y - character::place(app, walker).y,
        character::state(app, walker),
    );
    app.world_mut().despawn(walker);
    found
}

// A cast of the library can find the side of a deck that the character only grazes. It was
// taken for ground, and the character went down beside it by its whole reach in one step.
#[test]
fn req_phys_022_a_character_that_grazes_the_side_of_a_deck_does_not_stand_on_it() {
    let mut app = new_app();
    character::block(&mut app, Vec3::ZERO, Vec3::new(DECK, 0.1, DECK));
    let flat = [&shapes()[0], &shapes()[2], &shapes()[3]].map(Clone::clone);
    for (shape, collider) in &flat {
        for index in 0..180 {
            let past = 0.00001 * (index / 3 + 1) as f32;
            let down = [0.03, 0.1, 0.1386][index % 3];
            let (fell, state) = graze(&mut app, collider, past, down);
            let what = format!("a {shape} {past} m past the edge: {fell} m, {state:?}");
            assert!(!state.grounded && state.ground.is_none(), "{what}");
            assert!(fell.abs() <= 0.001, "{what}");
        }
    }
}

// The other side of the rule: a capsule that is over the rim by so little that the contact is
// steeper than 5 % has no ground, and a little further in it has.
#[test]
fn req_phys_022_a_character_over_a_rim_stands_on_it_until_the_contact_is_as_steep_as_a_wall() {
    let mut app = new_app();
    let deck = character::block(&mut app, Vec3::ZERO, Vec3::new(DECK, 0.1, DECK));
    let capsule = Collider::capsule(0.6, 0.3);
    for down in [0.03, 0.1, 0.1386] {
        for inside in [0.0001, 0.0002, 0.0003, 0.00036] {
            let (fell, state) = graze(&mut app, &capsule, -inside, down);
            let what = format!("{inside} m inside, {down} m down: {fell} m, {state:?}");
            assert!(!state.grounded && state.ground.is_none(), "{what}");
            assert!(fell.abs() <= 0.001, "{what}");
        }
        for inside in [0.0007, 0.001, 0.002] {
            let (_, state) = graze(&mut app, &capsule, -inside, down);
            let what = format!("{inside} m inside, {down} m down: {state:?}");
            assert_eq!(state.ground, Some(deck), "{what}");
        }
    }
}
