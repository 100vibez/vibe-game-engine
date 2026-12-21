//! The character walks along the path while Left or Right is held (REQ-AUDIO-030, 3).

use vibe_engine::prelude::*;

use super::scene::{Walker, WALK_END};

/// The walking speed, in metres per second.
pub(crate) const WALK_SPEED: f32 = 1.4;

/// The direction along x in which the character should walk: -1, 0 or 1. It stops with no key
/// or both keys held, and at the end of the path it is walking towards.
fn direction(left: bool, right: bool, x: f32) -> f32 {
    match (left, right) {
        (false, true) if x < WALK_END => 1.0,
        (true, false) if x > -WALK_END => -1.0,
        _ => 0.0,
    }
}

/// Sets the walk of the character from the arrow keys and where it stands.
pub(crate) fn walk_system(
    keyboard: Res<Keyboard>,
    mut walkers: Query<(&Transform, &mut CharacterMotion), With<Walker>>,
) {
    let left = keyboard.pressed(KeyCode::ArrowLeft);
    let right = keyboard.pressed(KeyCode::ArrowRight);
    for (place, mut motion) in &mut walkers {
        let walk = Vec3::X * WALK_SPEED * direction(left, right, place.position.x);
        if motion.walk != walk {
            motion.walk = walk;
        }
    }
}
