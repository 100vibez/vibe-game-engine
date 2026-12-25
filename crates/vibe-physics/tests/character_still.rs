//! A character that stands does not move, on any ground and with any shape (REQ-PHYS-022,
//! criterion 4; issue #1307).
//!
//! The library answers how far a shape can go down only to a part of a millimetre, and a
//! character that followed such an answer went down and up again in every step.

mod character;
mod common;

use common::{app as new_app, steps};
use glam::{Quat, Vec3};
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

/// The skin of the default character.
const SKIN: f32 = 0.02;

/// The shapes a character is tried with, and how far the bottom of each is under its centre.
fn shapes() -> [(&'static str, Collider, f32); 4] {
    [
        ("capsule", Collider::capsule(0.6, 0.3), 0.9),
        ("cylinder", Collider::cylinder(0.9, 0.3), 0.9),
        ("box", Collider::cuboid(0.3, 0.9, 0.3), 0.9),
        ("ball", Collider::sphere(0.5), 0.5),
    ]
}

/// A static collider at a place.
fn ground(app: &mut App, transform: Transform, collider: Collider) {
    app.world_mut()
        .spawn((transform, RigidBodyType::Static, collider));
}

/// A ground whose top is at height zero around `centre`, and how far from `centre` along X
/// and Z the characters are put.
struct Ground {
    name: &'static str,
    make: fn(&mut App),
    centre: Vec3,
    reach: (f32, f32),
}

/// The landing of the scene in which the fault was seen: a box of 6 × 4 × 2.2 m.
fn landing(app: &mut App) {
    let at = Transform::from_xyz(5.5, -2.0, -9.4);
    ground(app, at, Collider::cuboid(3.0, 2.0, 1.1));
}

/// A floor of 100 × 100 m.
fn floor(app: &mut App) {
    let at = Transform::from_xyz(0.0, -0.5, 0.0);
    ground(app, at, Collider::cuboid(50.0, 0.5, 50.0));
}

/// A floor of 100 × 100 m, turned about Y, so that its sides are not along the axes.
fn turned_floor(app: &mut App) {
    let at = Transform::from_xyz(0.0, -0.5, 0.0).with_rotation(Quat::from_rotation_y(0.7));
    ground(app, at, Collider::cuboid(50.0, 0.5, 50.0));
}

/// Two boxes side by side with their tops at the same height; the seam is along Z at x = 0.
fn two_boxes(app: &mut App) {
    for x in [-2.0, 2.0] {
        let at = Transform::from_xyz(x, -1.0, 0.0);
        ground(app, at, Collider::cuboid(2.0, 1.0, 3.0));
    }
}

/// A floor of 20 × 20 m made of two triangles.
fn triangles(app: &mut App) {
    let vertices = [(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)]
        .map(|(x, z)| Vec3::new(x, 0.0, z))
        .to_vec();
    let indices = vec![[0, 2, 1], [0, 3, 2]];
    let shape = ColliderShape::TriMesh { vertices, indices };
    ground(app, Transform::IDENTITY, Collider::new(shape));
}

fn grounds() -> [Ground; 5] {
    let ground = |name, make, centre, reach| Ground {
        name,
        make,
        centre,
        reach,
    };
    [
        ground("landing", landing, Vec3::new(5.5, 0.0, -9.4), (2.6, 0.75)),
        ground("floor", floor, Vec3::ZERO, (30.0, 30.0)),
        ground("turned floor", turned_floor, Vec3::ZERO, (30.0, 30.0)),
        ground("two boxes", two_boxes, Vec3::ZERO, (0.45, 2.5)),
        ground("triangles", triangles, Vec3::ZERO, (8.0, 8.0)),
    ]
}

/// The heights of a character on a ground that is alone in its world ([`heights_in`]).
fn heights(make: fn(&mut App), collider: Collider, at: Vec3) -> Vec<f32> {
    let mut app = new_app();
    make(&mut app);
    heights_in(&mut app, collider, at)
}

/// Puts a character with `collider` at `at`, lets it settle for two seconds, gives its
/// height in each of the next six steps, and takes it away again.
fn heights_in(app: &mut App, collider: Collider, at: Vec3) -> Vec<f32> {
    let walker = app.world_mut().spawn((
        Transform::from_position(at),
        RigidBodyType::KinematicPositionBased,
        collider,
        CharacterController::default(),
        CharacterMotion::default(),
    ));
    steps(app, 120);
    let path = character::track(app, walker, 6);
    app.world_mut().despawn(walker);
    path.iter().map(|place| place.y).collect()
}

/// The places of a grid of `count` × `count` around the centre of a ground, each with three
/// heights to start from: at rest, a little over it, and a fall of 0.31 m.
fn places(ground: &Ground, bottom: f32, count: usize) -> Vec<Vec3> {
    let mut places = Vec::new();
    for x in 0..count {
        for z in 0..count {
            let part = |index: usize| 2.0 * (index as f32 + 0.37) / count as f32 - 1.0;
            for over in [0.0, 0.013, 0.31] {
                let across = Vec3::new(part(x) * ground.reach.0, 0.0, part(z) * ground.reach.1);
                places.push(ground.centre + across + Vec3::Y * (bottom + SKIN + over));
            }
        }
    }
    places
}

/// How far, in metres, a character moved over these steps or stands off the height `rest`.
/// `None` when its height is the same in every bit and it keeps its skin to the ground.
fn fault(found: &[f32], rest: f32) -> Option<f32> {
    let low = found.iter().copied().fold(f32::MAX, f32::min);
    let high = found.iter().copied().fold(f32::MIN, f32::max);
    let off = (low - rest).abs().max((high - rest).abs());
    (high != low || off > 1.5e-4).then_some((high - low).max(off))
}

/// The places of a ground at which a character with a shape does not stand still, in
/// words. `None` when it stands still at all of them.
fn faults(ground: &Ground, (shape, collider, bottom): (&str, Collider, f32)) -> Option<String> {
    let places = places(ground, bottom, 7);
    let rest = bottom + SKIN;
    // One world for all the places: the characters stand in it one after the other.
    let mut app = new_app();
    (ground.make)(&mut app);
    let faults: Vec<f32> = places
        .iter()
        .filter_map(|&at| fault(&heights_in(&mut app, collider.clone(), at), rest))
        .collect();
    let worst = faults.iter().copied().fold(0.0, f32::max) * 1000.0;
    let (count, of, name) = (faults.len(), places.len(), ground.name);
    let words = format!("a {shape} on the {name}: {count} of {of} places, by up to {worst:.3} mm");
    (count > 0).then_some(words)
}

/// Checks that a character of every shape stands still at every place of the ground `name`.
fn stands_still_on(name: &str) {
    let mut grounds = grounds().into_iter();
    let ground = grounds.find(|ground| ground.name == name);
    let ground = ground.expect("a ground of this name");
    let shapes = shapes().into_iter();
    let moving: Vec<String> = shapes.filter_map(|shape| faults(&ground, shape)).collect();
    assert!(moving.is_empty(), "{moving:#?}");
}

// REQ-PHYS-022, criterion 4. There is one test for each ground, so that each takes seconds
// without optimisation.
#[test]
fn req_phys_022_a_character_that_stands_does_not_move_on_a_landing() {
    stands_still_on("landing");
}

#[test]
fn req_phys_022_a_character_that_stands_does_not_move_on_a_large_floor() {
    stands_still_on("floor");
}

#[test]
fn req_phys_022_a_character_that_stands_does_not_move_on_a_turned_floor() {
    stands_still_on("turned floor");
}

#[test]
fn req_phys_022_a_character_that_stands_does_not_move_on_two_boxes() {
    stands_still_on("two boxes");
}

#[test]
fn req_phys_022_a_character_that_stands_does_not_move_on_triangles() {
    stands_still_on("triangles");
}

// REQ-PHYS-022, criterion 4: the place and the numbers of issue #1307
#[test]
fn req_phys_022_a_character_stands_still_on_the_landing_of_issue_1307() {
    for over in [0.0, 0.001, 0.05, 0.3, 1.0] {
        let at = Vec3::new(7.004_465, character::STANDING + over, -9.400_046);
        let found = heights(landing, Collider::capsule(0.6, 0.3), at);
        assert!(found.iter().all(|&y| y == found[0]), "{over}: {found:?}");
        let off = found[0] - character::STANDING;
        assert!(off.abs() < 1.0e-4, "from {over} over its rest: {off}");
    }
}

/// A room of one mesh: a floor of 6 × 10 m at height zero, and a wall 3 m high at x = 1.
fn room(app: &mut App) {
    let vertices = [
        (-5.0, 0.0, -5.0),
        (1.0, 0.0, -5.0),
        (1.0, 0.0, 5.0),
        (-5.0, 0.0, 5.0),
        (1.0, 3.0, -5.0),
        (1.0, 3.0, 5.0),
    ]
    .map(|(x, y, z)| Vec3::new(x, y, z))
    .to_vec();
    let indices = vec![[0, 2, 1], [0, 3, 2], [1, 2, 5], [1, 5, 4]];
    let shape = ColliderShape::TriMesh { vertices, indices };
    ground(app, Transform::IDENTITY, Collider::new(shape));
}

/// A floor box of 4 × 4 m with its top at height zero, and a wall box on it from x = 1.
fn floor_and_wall(app: &mut App) {
    character::block(app, Vec3::new(0.0, -0.5, 0.0), Vec3::new(2.0, 0.5, 2.0));
    character::block(app, Vec3::new(1.5, 1.0, 0.0), Vec3::new(0.5, 1.0, 2.0));
}

fn ramp_of_20(app: &mut App) {
    character::ramp(app, 20.0);
}

fn ramp_of_40(app: &mut App) {
    character::ramp(app, 40.0);
}

/// A case of the test below: its name, its ground, the x of the character, and whether
/// the character stands on level ground at height zero there.
type Case = (&'static str, fn(&mut App), f32, bool);

/// The test character at a wall, at an edge and on a mesh. The walls are at x = 1, and the
/// character keeps 0.32 m to them; the edge of the floor box is at x = -2.
const CASES: [Case; 7] = [
    ("at the wall of a mesh", room, 0.68, true),
    ("pressed to the wall of a mesh", room, 0.6795, true),
    ("on a mesh", room, -1.0, true),
    ("at a wall", floor_and_wall, 0.68, true),
    ("pressed to a wall", floor_and_wall, 0.679, true),
    ("at an edge", floor_and_wall, -1.9, true),
    ("over an edge", floor_and_wall, -2.1, false),
];

// REQ-PHYS-022, criterion 4. These cases stood still before the ground was measured by
// closest points too; they keep the parts of that measure in order: a mesh whose closest
// point is on a wall, what is beside the character, an edge, and ground that is not level.
#[test]
fn req_phys_022_a_character_stands_still_at_a_wall_at_an_edge_and_on_a_slope() {
    let capsule = || Collider::capsule(0.6, 0.3);
    for (name, make, x, level) in CASES {
        let at = Vec3::new(x, character::STANDING + 0.005, 0.1);
        let found = heights(make, capsule(), at);
        assert!(found.iter().all(|&y| y == found[0]), "{name}: {found:?}");
        let off = found[0] - character::STANDING;
        assert!(!level || off.abs() < 1.5e-4, "{name}: {off} from its skin");
    }
    let slopes: [(fn(&mut App), f32); 2] = [(ramp_of_20, 20.0), (ramp_of_40, 40.0)];
    for (make, degrees) in slopes {
        let at = character::on_ramp(degrees, 3.0) + Vec3::Y * 0.01;
        let found = heights(make, capsule(), at);
        assert!(
            found.iter().all(|&y| y == found[0]),
            "{degrees}°: {found:?}"
        );
    }
}
