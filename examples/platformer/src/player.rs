//! The character: a body of 2D physics that runs and jumps, and a sprite that plays the list
//! of frames of what it does.
//!
//! The body is dynamic: gravity pulls it, and the colliders of the ground hold it. The game
//! sets its speed to the left and the right from the keys, and its speed upwards when it
//! jumps. `vibe-physics-2d` has no controller for characters, so this is done here.

use vibe_engine::prelude::*;
use vibe_physics_2d as physics;

use crate::{JUMP, PIXELS_PER_UNIT, RUN};

/// The sheet of the character.
pub const SHEET: &str = "sprites/hero.vsheet";

/// Where the character comes into the level, and comes back after a fall: in the air over
/// the ground at the left.
pub const START: Vec2 = Vec2::new(3.5, 6.0);

/// Half the width and half the height of the body: 10 × 14 pixels of the pictures.
pub const HALF_SIZE: Vec2 = Vec2::new(5.0 / 16.0, 7.0 / 16.0);

/// Units of the world in a second, to the left or the right.
pub const RUN_SPEED: f32 = 6.0;

/// The speed upwards at the start of a jump. With [`crate::GRAVITY`] the character rises
/// 12² / (2 × 30) = 2.4 units: over two tiles.
pub const JUMP_SPEED: f32 = 12.0;

/// The character has fallen out of the level when it is lower than this.
const LOWEST: f32 = -2.0;

/// How far under its feet the character looks for ground.
const GROUND_GAP: f32 = 0.05;

/// The point of the sprite that is at the middle of the body: the feet are at the lower edge
/// of a cell of 16 pixels, and the middle of the body is 7 pixels above them.
const ANCHOR: [f32; 2] = [0.5, 9.0 / 16.0];

/// The character.
#[derive(Debug, Default)]
pub struct Player {
    /// Whether it stands on something, after the last step of the physics.
    pub stands: bool,
}
component!(Player);

/// Puts the character at the start, with its body and its sprite.
pub(crate) fn spawn(commands: &mut Commands) {
    commands.spawn((
        Player::default(),
        Transform::from_position(START.extend(0.0)),
        Sprite::default()
            .with_pixels_per_unit(PIXELS_PER_UNIT)
            .with_anchor(ANCHOR),
        SpriteAnimation::new(SHEET, "idle"),
        physics::RigidBodyType::Dynamic,
        physics::Collider::cuboid(HALF_SIZE.x, HALF_SIZE.y).with_friction(0.0),
        // A character does not tip over.
        physics::LockedAxes::rotation_locked(),
        physics::Velocity::default(),
    ));
}

/// Runs as the keys say, and jumps when the key of the jump goes down while the character
/// stands. In the air it can still be steered.
pub(crate) fn run_and_jump(
    world: Res<physics::PhysicsWorld>,
    actions: Res<InputActions>,
    (keyboard, mouse, touches): (Res<Keyboard>, Res<Mouse>, Res<Touches>),
    mut players: Query<(Entity, &Transform, &mut Player, &mut physics::Velocity)>,
) {
    let run = actions.axis(RUN, &keyboard, &mouse, &touches);
    let jump = actions.just_pressed(JUMP, &keyboard, &mouse, &touches);
    for (entity, transform, mut player, mut velocity) in &mut players {
        player.stands = stands(&world, entity, transform.position.truncate());
        let mut speed = Vec2::new(run * RUN_SPEED, velocity.linear.y);
        if jump && player.stands {
            speed.y = JUMP_SPEED;
        }
        velocity.linear = speed;
    }
}

/// Whether the body whose middle is at `middle` stands on a collider: a box as high as the
/// lower half of the body, and a little narrower, so that it does not touch walls, meets a
/// surface that faces up when it moves down by [`GROUND_GAP`].
fn stands(world: &physics::PhysicsWorld, body: Entity, middle: Vec2) -> bool {
    let half = Vec2::new(HALF_SIZE.x - 0.05, HALF_SIZE.y / 2.0);
    let feet = physics::ColliderShape::cuboid(half.x, half.y);
    let start = middle - Vec2::new(0.0, half.y);
    let others = physics::QueryFilter::new()
        .excluding(body)
        .without_sensors();
    let hit = world.shape_cast(&feet, start, 0.0, Vec2::NEG_Y, GROUND_GAP, &others);
    hit.is_some_and(|hit| hit.normal.y > 0.7)
}

/// Puts the character back at the start when it fell out of the level.
pub(crate) fn start_again_after_a_fall(
    mut players: Query<(&mut Transform, &mut physics::Velocity), With<Player>>,
) {
    for (mut transform, mut velocity) in &mut players {
        if transform.position.y < LOWEST {
            transform.position = START.extend(transform.position.z);
            *velocity = physics::Velocity::default();
        }
    }
}

/// Plays the list of what the character does, and turns it to where it runs.
pub(crate) fn choose_frames(
    mut players: Query<(
        &Player,
        &physics::Velocity,
        &mut Sprite,
        &mut SpriteAnimation,
    )>,
) {
    for (player, velocity, mut sprite, mut animation) in &mut players {
        let speed = velocity.linear;
        if speed.x != 0.0 {
            sprite.mirror_x = speed.x < 0.0;
        }
        animation.play(list_of(player.stands, speed));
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
        assert_eq!(list_of(false, Vec2::new(RUN_SPEED, JUMP_SPEED)), "jump");
        assert_eq!(list_of(false, Vec2::new(0.0, -1.0)), "fall");
    }

    #[test]
    fn the_feet_of_the_sprite_are_at_the_lower_edge_of_the_body() {
        let pixels_below_the_middle = (1.0 - ANCHOR[1]) * 16.0;
        assert_eq!(pixels_below_the_middle / PIXELS_PER_UNIT, HALF_SIZE.y);
    }
}
