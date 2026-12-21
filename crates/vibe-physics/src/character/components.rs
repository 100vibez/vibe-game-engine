//! The components of a character: its settings, what the game asks of it, and what it did
//! (ADR-0025, ADR-0113).

use serde::{Deserialize, Serialize};
use vibe_core::ecs::Entity;

use super::Vector;

/// Makes an entity a character that walks, climbs steps and slopes, falls and jumps.
///
/// The entity also needs `RigidBodyType::KinematicPositionBased` and a `Collider`, best a
/// capsule. The system `move_characters` moves it in each fixed step, by the
/// [`CharacterMotion`] that the game sets, and writes a [`CharacterState`]. It gives the
/// entity the two components when it lacks them.
///
/// Up is +Y. The defaults come from shipped engines; ADR-0025 says where each one is from.
/// In 2D the lengths are in the units of the game, and a capsule or a box is the shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterController {
    /// The highest step, in metres, that the character climbs while it walks. Default `0.3`.
    pub max_step_height: f32,
    /// The steepest slope, in degrees from the horizontal, that the character walks up and
    /// stands on. On a steeper one it slides down. Default `45`.
    pub max_slope_degrees: f32,
    /// How far down, in metres, a character that stood on the ground follows the ground
    /// after a step, as down a slope or a stair. Default `0.3`.
    pub snap_to_ground: f32,
    /// The gap, in metres, that the character keeps to what it touches. Not zero.
    /// Default `0.02`.
    pub skin: f32,
    /// How high, in metres, a jump lifts the character under the gravity of
    /// `PhysicsConfig` times `gravity_scale`. Default `1.0`.
    pub jump_height: f32,
    /// Multiplies gravity for the character. Default `1.0`.
    pub gravity_scale: f32,
    /// The mass, in kilograms, with which the character pushes dynamic bodies. `0` pushes
    /// nothing. Default `100`.
    pub mass: f32,
}

impl Default for CharacterController {
    fn default() -> Self {
        Self {
            max_step_height: 0.3,
            max_slope_degrees: 45.0,
            snap_to_ground: 0.3,
            skin: 0.02,
            jump_height: 1.0,
            gravity_scale: 1.0,
            mass: 100.0,
        }
    }
}

/// What the game asks of a character for the next fixed steps.
///
/// It can be set in any phase. The steps read it until the game changes it, except `jump`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CharacterMotion {
    /// The velocity, in metres per second, with which the character walks, in world axes.
    /// On a translating 3D platform this is relative to the deck (REQ-PHYS-033).
    /// The part along Y is not used: the controller moves the character up and down.
    pub walk: Vector,
    /// Asks for a jump. The next step jumps when the character stands on the ground, and
    /// sets it back to `false` in either case.
    pub jump: bool,
    /// Asks to drop through the ground that is solid only from one side (`OneWay`). The
    /// next step drops when the character stands on such ground, and sets it back to
    /// `false` in either case. The character then falls through it, as through any
    /// one-way collider that it is not wholly on the solid side of.
    #[cfg(dim2)]
    pub drop: bool,
}

impl CharacterMotion {
    /// A motion that walks with `walk`, without a jump.
    #[must_use]
    pub fn walking(walk: Vector) -> Self {
        Self {
            walk,
            ..Self::default()
        }
    }
}

/// What a character did in the last fixed step. The controller writes it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CharacterState {
    /// The character stands on ground that is not steeper than `max_slope_degrees`.
    pub grounded: bool,
    /// The character touches ground under it that is too steep to stand on.
    pub sliding: bool,
    /// The entity of the ground that the character stands on.
    pub ground: Option<Entity>,
    /// How far the character moved in the step, divided by the length of the step.
    pub velocity: Vector,
    /// The speed along +Y that the controller keeps from step to step: positive while the
    /// character rises after a jump, negative while it falls, zero on the ground. The game
    /// can set it, to throw the character up.
    pub vertical_speed: f32,
}
