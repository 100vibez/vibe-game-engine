//! A character that walks, climbs steps and slopes, falls and jumps, moved in the fixed
//! step by the kinematic character controller of Rapier (ADR-0025).

mod components;
mod ground;
mod movement;
mod push;
mod stairs;

pub use components::{CharacterController, CharacterMotion, CharacterState};
pub use movement::move_characters;

vibe_core::component!(CharacterController);
vibe_core::component!(CharacterMotion);
vibe_core::component!(CharacterState);
