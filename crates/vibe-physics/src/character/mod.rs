//! A character that walks, climbs steps and slopes, falls and jumps, moved in the fixed
//! step by the kinematic character controller of Rapier (ADR-0025). The same code serves 3D
//! and 2D (ADR-0113): up is +Y in both, and "across" is X and Z in 3D, X in 2D.

mod components;
mod exact;
mod ground;
mod movement;
mod push;
mod stairs;

pub use components::{CharacterController, CharacterMotion, CharacterState};
pub use movement::move_characters;
#[cfg(dim2)]
pub(crate) use movement::Body;

vibe_core::component!(CharacterController);
vibe_core::component!(CharacterMotion);
vibe_core::component!(CharacterState);

/// A vector of the dimension that the crate is built for.
#[cfg(dim2)]
pub(crate) type Vector = glam::Vec2;
/// A vector of the dimension that the crate is built for.
#[cfg(dim3)]
pub(crate) type Vector = glam::Vec3;

/// The part of a vector across up: without its part along Y.
fn across(mut vector: Vector) -> Vector {
    vector.y = 0.0;
    vector
}
