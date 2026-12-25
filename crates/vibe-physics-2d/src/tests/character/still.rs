//! A character in 2D that stands does not move, on any ground and with any shape
//! (REQ-PHYS-030, with criterion 4 of REQ-PHYS-022; issue #1307).

use glam::Vec2;
use vibe_core::{App, Transform};

use super::super::{app as new_app, steps};
use super::{block, track};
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

/// Puts a character with `collider` at `at`, lets it settle for two seconds, and gives its
/// height in each of the next six steps.
fn heights(make: fn(&mut App), collider: Collider, at: Vec2) -> Vec<f32> {
    let mut app = new_app();
    make(&mut app);
    let walker = app.world_mut().spawn((
        Transform::from_position(at.extend(0.0)),
        RigidBodyType::KinematicPositionBased,
        collider,
        CharacterController::default(),
        CharacterMotion::default(),
    ));
    steps(&mut app, 120);
    let path = track(&mut app, walker, 6);
    path.iter().map(|place| place.y).collect()
}

// REQ-PHYS-030, with criterion 4 of REQ-PHYS-022
#[test]
fn req_phys_030_a_character_that_stands_does_not_move_on_any_ground() {
    let shapes = [
        ("capsule", Collider::capsule(0.6, 0.3), 0.9),
        ("box", Collider::cuboid(0.3, 0.9), 0.9),
        ("circle", Collider::circle(0.5), 0.5),
    ];
    let grounds: [(&str, fn(&mut App), f32, f32); 3] = [
        ("landing", landing, 5.5, 2.6),
        ("floor", floor, 0.0, 30.0),
        ("outline", outline, 0.0, 25.0),
    ];
    let mut moving = Vec::new();
    for (ground, make, centre, reach) in grounds {
        for (shape, collider, bottom) in &shapes {
            let rest = bottom + SKIN;
            let faults: Vec<f32> = places(centre, reach, rest)
                .filter_map(|at| fault(&heights(make, collider.clone(), at), rest))
                .collect();
            let worst = faults.iter().copied().fold(0.0, f32::max) * 1000.0;
            let count = faults.len();
            let words = format!("a {shape} on the {ground}: {count} of 120, up to {worst:.3} mm");
            moving.extend((count > 0).then_some(words));
        }
    }
    assert!(moving.is_empty(), "{moving:#?}");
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
/// `None` when its height is the same in every bit and it keeps its skin to the ground.
fn fault(found: &[f32], rest: f32) -> Option<f32> {
    let low = found.iter().copied().fold(f32::MAX, f32::min);
    let high = found.iter().copied().fold(f32::MIN, f32::max);
    let off = (low - rest).abs().max((high - rest).abs());
    (high != low || off > 1.5e-4).then_some((high - low).max(off))
}
