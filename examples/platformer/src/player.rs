//! The character: a character of 2D physics that runs and jumps, and a sprite that plays the
//! list of frames of what it does.
//!
//! The engine's `CharacterController` moves it: a kinematic box that walks up low steps,
//! keeps to the ground, stops at walls and jumps. The game sets how fast it walks and when it
//! jumps or drops through a platform (`CharacterMotion`), and reads whether it stands
//! (`CharacterState`). The sizes are in tiles: a tile is one unit.

use vibe_engine::prelude::*;
use vibe_physics_2d as physics;

use crate::mode::Mode;
use crate::sound::{self, Effect};
use crate::{DOWN, JUMP, PIXELS_PER_UNIT, RUN};

/// The sheet of the character.
pub const SHEET: &str = "sprites/hero.vsheet";

/// Where the character comes into the level, and comes back after a fall: in the air over
/// the ground at the left.
pub const START: Vec2 = Vec2::new(3.5, 7.0);

/// Half the width and half the height of the body: 10 × 14 pixels of the pictures.
pub const HALF_SIZE: Vec2 = Vec2::new(5.0 / 16.0, 7.0 / 16.0);

/// Units of the world in a second, to the left or the right.
pub const RUN_SPEED: f32 = 6.0;

/// How high a jump lifts the feet: over two tiles. With [`crate::GRAVITY`] a jump starts at
/// √(2 × 30 × 2.4) = 12 units a second.
pub const JUMP_HEIGHT: f32 = 2.4;

/// The gap that the body keeps to the ground and the walls: a sixth of a pixel, which the
/// pictures do not show.
pub const SKIN: f32 = 0.01;

/// The highest step that the character walks up: four pixels. A crate, a whole tile, is
/// jumped onto.
const STEP_HEIGHT: f32 = 0.25;

/// How far down the character follows the ground after a step, as off a ledge lower than
/// [`STEP_HEIGHT`].
const SNAP: f32 = 0.25;

/// The character has fallen out of the level when it is lower than this.
const LOWEST: f32 = -2.0;

/// The character reached the flag when the middle of its body is right of this: the left
/// edge of the column of the flag, 92 of the level.
pub const FLAG: f32 = 92.0;

/// The frame of the list `run` at which a foot comes down, for the sound of a step: every
/// other footfall, once in each round of the list.
const STEP_FRAME: usize = 0;

/// The point of the sprite that is at the middle of the body: the feet are at the lower edge
/// of a cell of 16 pixels, and the middle of the body is 7 pixels above them.
const ANCHOR: [f32; 2] = [0.5, 9.0 / 16.0];

/// The character.
#[derive(Debug, Default)]
pub struct Player;
component!(Player);

/// What the feet did in the last frame, to hear when they leave the ground or come down.
#[derive(Debug, Default)]
pub struct Feet {
    /// Whether the character stood.
    stood: bool,
    /// Whether the last jump was asked with the key [`DOWN`] held: a drop through planks.
    dropping: bool,
    /// The frame of the list that the sprite showed.
    frame: Option<usize>,
}
component!(Feet);

/// The settings of the controller, in tiles.
#[must_use]
pub fn controller() -> physics::CharacterController {
    physics::CharacterController {
        max_step_height: STEP_HEIGHT,
        snap_to_ground: SNAP,
        skin: SKIN,
        jump_height: JUMP_HEIGHT,
        // The level has nothing loose to push.
        mass: 0.0,
        ..physics::CharacterController::default()
    }
}

/// Puts the character at the start, with its body and its sprite.
pub(crate) fn spawn(commands: &mut Commands) {
    commands.spawn((
        Player,
        Transform::from_position(START.extend(0.0)),
        Sprite::default()
            .with_pixels_per_unit(PIXELS_PER_UNIT)
            .with_anchor(ANCHOR),
        SpriteAnimation::new(SHEET, "idle"),
        physics::RigidBodyType::KinematicPositionBased,
        physics::Collider::cuboid(HALF_SIZE.x, HALF_SIZE.y),
        controller(),
        physics::CharacterMotion::default(),
        physics::CharacterState::default(),
        Feet::default(),
    ));
}

/// Runs as the keys say, and jumps when the key of the jump goes down; in the air it can
/// still be steered. With the key [`DOWN`] held, the key of the jump drops through a platform
/// that is solid only from above. On other ground it jumps: the controller drops only from
/// one-way ground, and a drop leaves the ground before the jump is tried.
///
/// Only while the level is played: after the flag the character stands still.
pub(crate) fn run_and_jump(
    (actions, mode): (Res<InputActions>, Res<Mode>),
    (keyboard, mouse, touches): (Res<Keyboard>, Res<Mouse>, Res<Touches>),
    mut players: Query<(&mut physics::CharacterMotion, &mut Feet), With<Player>>,
) {
    let playing = *mode == Mode::Playing;
    let run = actions.axis(RUN, &keyboard, &mouse, &touches);
    let jump = playing && actions.just_pressed(JUMP, &keyboard, &mouse, &touches);
    let down = actions.pressed(DOWN, &keyboard, &mouse, &touches);
    for (mut motion, mut feet) in &mut players {
        motion.walk = Vec2::new(if playing { run * RUN_SPEED } else { 0.0 }, 0.0);
        if jump {
            motion.jump = true;
            motion.drop = down;
            feet.dropping = down;
        }
    }
}

/// Puts the character back at the start when it fell out of the level, with a sound.
pub(crate) fn start_again_after_a_fall(
    mut commands: Commands,
    mut players: Query<(&mut Transform, &mut physics::CharacterState), With<Player>>,
) {
    for (mut transform, mut state) in &mut players {
        if transform.position.y < LOWEST {
            transform.position = START.extend(transform.position.z);
            state.vertical_speed = 0.0;
            sound::play(&mut commands, Effect::Fall);
        }
    }
}

/// Ends the level when the character reaches the flag, with a fanfare.
pub(crate) fn reach_the_flag(
    mut commands: Commands,
    mut mode: ResMut<Mode>,
    players: Query<&Transform, With<Player>>,
) {
    if *mode != Mode::Playing {
        return;
    }
    if players.iter().any(|transform| transform.position.x >= FLAG) {
        *mode = Mode::Cleared;
        sound::play(&mut commands, Effect::Flag);
    }
}

/// Plays the sounds of the feet: a jump, a drop through the planks, a landing, and a step on
/// every other footfall while the character runs.
pub(crate) fn sounds_of_the_feet(
    mut commands: Commands,
    mut players: Query<(&physics::CharacterState, &SpriteAnimation, &mut Feet)>,
) {
    for (state, animation, mut feet) in &mut players {
        let frame = (animation.list == "run")
            .then(|| animation.frame())
            .flatten();
        let effect = match (feet.stood, state.grounded) {
            (true, false) if state.vertical_speed > 0.0 => Some(Effect::Jump),
            (true, false) if feet.dropping => Some(Effect::Drop),
            (false, true) => Some(Effect::Land),
            (true, true) if frame == Some(STEP_FRAME) && feet.frame != frame => Some(Effect::Step),
            _ => None,
        };
        if let Some(effect) = effect {
            sound::play(&mut commands, effect);
        }
        if feet.stood != state.grounded {
            feet.dropping = false;
        }
        feet.stood = state.grounded;
        feet.frame = frame;
    }
}

/// Plays the list of what the character does, and turns it to where it runs.
pub(crate) fn choose_frames(
    mut players: Query<(
        &physics::CharacterMotion,
        &physics::CharacterState,
        &mut Sprite,
        &mut SpriteAnimation,
    )>,
) {
    for (motion, state, mut sprite, mut animation) in &mut players {
        let speed = Vec2::new(motion.walk.x, state.vertical_speed);
        if speed.x != 0.0 {
            sprite.mirror_x = speed.x < 0.0;
        }
        animation.play(list_of(state.grounded, speed));
    }
}

/// The list of `hero.vsheet` for a character that stands or not, at a speed.
fn list_of(stands: bool, speed: Vec2) -> &'static str {
    match (stands, speed.x != 0.0, speed.y > 0.0) {
        (false, _, true) => "jump",
        (false, _, false) => "fall",
        (true, true, _) => "run",
        (true, false, _) => "idle",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_follows_what_the_character_does() {
        assert_eq!(list_of(true, Vec2::ZERO), "idle");
        assert_eq!(list_of(true, Vec2::new(-RUN_SPEED, 0.0)), "run");
        assert_eq!(list_of(false, Vec2::new(RUN_SPEED, 12.0)), "jump");
        assert_eq!(list_of(false, Vec2::new(0.0, -1.0)), "fall");
    }

    #[test]
    fn the_feet_of_the_sprite_are_at_the_lower_edge_of_the_body() {
        let pixels_below_the_middle = (1.0 - ANCHOR[1]) * 16.0;
        assert_eq!(pixels_below_the_middle / PIXELS_PER_UNIT, HALF_SIZE.y);
    }
}
