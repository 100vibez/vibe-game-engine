//! A character in 2D that stands does not move, on any ground and with any shape
//! (REQ-PHYS-030, with criterion 4 of REQ-PHYS-022; issue #1307).

use glam::{Vec2, Vec3};
use vibe_core::{App, Transform};

use super::super::{app as new_app, steps};
use super::{block, character, place, state, track, RADIUS, STANDING};
use crate::{CharacterController, CharacterMotion, Collider, ColliderShape, RigidBodyType};

/// The skin of the default character.
const SKIN: f32 = 0.02;

/// A box of 6 × 4 m with its top at height zero.
fn landing(app: &mut App) {
    block(app, Vec2::new(5.5, -2.0), Vec2::new(3.0, 2.0));
}

/// A floor of 100 m.
fn floor(app: &mut App) {
    block(app, Vec2::new(0.0, -0.5), Vec2::new(50.0, 0.5));
}

/// A line of three segments at height zero, as the outline of the tiles of a map.
fn outline(app: &mut App) {
    let ends = [-30.0, -1.3, 2.9, 30.0];
    let segments = ends
        .windows(2)
        .map(|pair| [Vec2::new(pair[0], 0.0), Vec2::new(pair[1], 0.0)])
        .collect();
    let shape = ColliderShape::Segments { segments };
    app.world_mut()
        .spawn((Transform::IDENTITY, Collider::new(shape)));
}

/// A floor of 100 m with its top at a height of 200 m, where `f32` numbers are 15 µm apart.
fn high_floor(app: &mut App) {
    block(app, Vec2::new(0.0, 199.5), Vec2::new(50.0, 0.5));
}

/// How far from its skin a character may rest: the band inside which the controller does
/// not move it (0.1 mm), 2 µm for the rounding of the measure, and the spacing of `f32`
/// numbers at the height `height`.
fn band(height: f32) -> f32 {
    1.0e-4 + 2.0e-6 + f32::EPSILON * height.abs()
}

/// Puts a character with `collider` at `at`, lets it settle for 30 steps (a fall of 0.31 m
/// takes 15), gives its height in each of the next six steps, and takes it away again.
fn heights(app: &mut App, collider: Collider, at: Vec2) -> Vec<f32> {
    let walker = app.world_mut().spawn((
        Transform::from_position(at.extend(0.0)),
        RigidBodyType::KinematicPositionBased,
        collider,
        CharacterController::default(),
        CharacterMotion::default(),
    ));
    steps(app, 30);
    let path = track(app, walker, 6);
    app.world_mut().despawn(walker);
    path.iter().map(|place| place.y).collect()
}

/// A ground with a level top: how it is made, the x of its middle, how far from there the
/// characters are put, and the height of its top.
type Ground = (fn(&mut App), f32, f32, f32);

/// Checks that a capsule, a box and a circle stand still at 40 places of a ground, each
/// started at three heights. The characters of a shape stand in one world, one after the
/// other.
fn stands_still_on((make, centre, reach, top): Ground) {
    let shapes = [
        ("capsule", Collider::capsule(0.6, 0.3), 0.9),
        ("box", Collider::cuboid(0.3, 0.9), 0.9),
        ("circle", Collider::circle(0.5), 0.5),
    ];
    let mut moving = Vec::new();
    for (shape, collider, bottom) in shapes {
        let rest = top + bottom + SKIN;
        let mut app = new_app();
        make(&mut app);
        let faults: Vec<f32> = places(centre, reach, rest)
            .filter_map(|at| fault(&heights(&mut app, collider.clone(), at), rest))
            .collect();
        let worst = faults.iter().copied().fold(0.0, f32::max) * 1000.0;
        let count = faults.len();
        let words = format!("a {shape}: {count} of 120 places, by up to {worst:.3} mm");
        moving.extend((count > 0).then_some(words));
    }
    assert!(moving.is_empty(), "{moving:#?}");
}

// REQ-PHYS-030, with criterion 4 of REQ-PHYS-022. There is one test for each ground, so
// that each takes seconds.
#[test]
fn req_phys_030_a_character_that_stands_does_not_move_on_a_landing() {
    stands_still_on((landing, 5.5, 2.6, 0.0));
}

#[test]
fn req_phys_030_a_character_that_stands_does_not_move_on_a_large_floor() {
    stands_still_on((floor, 0.0, 30.0, 0.0));
}

#[test]
fn req_phys_030_a_character_that_stands_does_not_move_on_an_outline() {
    stands_still_on((outline, 0.0, 25.0, 0.0));
}

#[test]
fn req_phys_030_a_character_that_stands_does_not_move_on_a_floor_at_200_m() {
    stands_still_on((high_floor, 0.0, 30.0, 200.0));
}

/// Forty places along a ground, each with three heights to start from: at rest, a little
/// over it, and a fall of 0.31 m.
fn places(centre: f32, reach: f32, rest: f32) -> impl Iterator<Item = Vec2> {
    (0..40).flat_map(move |index| {
        let x = centre + reach * (2.0 * (index as f32 + 0.37) / 40.0 - 1.0);
        [0.0, 0.013, 0.31].map(|over| Vec2::new(x, rest + over))
    })
}

/// How far, in metres, a character moved over these steps or stands off the height `rest`.
/// `None` when its height is the same in every bit and it keeps its skin to the ground
/// within the band.
fn fault(found: &[f32], rest: f32) -> Option<f32> {
    let low = found.iter().copied().fold(f32::MAX, f32::min);
    let high = found.iter().copied().fold(f32::MIN, f32::max);
    let off = (low - rest).abs().max((high - rest).abs());
    (high != low || off > band(rest)).then_some((high - low).max(off))
}

// The rule for a graze is in the code that both controllers share (REQ-PHYS-022, criterion 4;
// issue #1418): a contact of the sweep that is as steep as a wall is not ground.
#[test]
fn req_phys_030_a_character_that_grazes_the_side_of_a_deck_does_not_stand_on_it() {
    let mut app = new_app();
    block(&mut app, Vec2::ZERO, Vec2::new(1.0, 0.1));
    for index in 0..180 {
        let past = 0.00001 * (index / 3 + 1) as f32;
        let down = [0.03, 0.1, 0.1386][index % 3];
        let stands = Vec2::new(0.0, 0.1 + STANDING);
        let walker = character(&mut app, stands);
        steps(&mut app, 10);
        assert!(state(&app, walker).grounded);
        let at = stands + Vec2::new(1.0 + RADIUS + SKIN + past, -down);
        let transform = app.world_mut().get_mut::<Transform>(walker);
        transform.expect("a character").position = Vec3::new(at.x, at.y, 0.0);
        steps(&mut app, 1);
        let (fell, state) = (at.y - place(&app, walker).y, state(&app, walker));
        app.world_mut().despawn(walker);
        let what = format!("{past} m past the edge: {fell} m, {state:?}");
        assert!(!state.grounded && state.ground.is_none(), "{what}");
        assert!(fell.abs() <= 0.001, "{what}");
    }
}
