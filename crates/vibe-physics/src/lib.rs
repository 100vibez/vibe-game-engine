//! Physics simulation for Vibe game engine.
//!
//! This crate provides physics simulation using [Rapier](https://rapier.rs/),
//! supporting both 2D and 3D physics via feature flags.
//!
//! # Features
//!
//! - `2d` - Enable 2D physics with rapier2d
//! - `3d` - Enable 3D physics with rapier3d (default)
//!
//! # Usage
//!
//! ```toml
//! # For 2D games
//! vibe-physics = { version = "0.1", default-features = false, features = ["2d"] }
//!
//! # For 3D games (default)
//! vibe-physics = { version = "0.1" }
//! ```

#![cfg_attr(not(any(feature = "2d", feature = "3d")), allow(unused))]

// Ensure at least one dimension is enabled
#[cfg(not(any(feature = "2d", feature = "3d")))]
compile_error!("Either feature \"2d\" or \"3d\" must be enabled for vibe-physics");

// With both features on (as in `--all-features`) the crate is built for 3D and never names
// `rapier2d`. A manifest cannot make two features exclusive, so the dependency is named here
// to keep the build free of the warning "unused dependency `rapier2d`".
#[cfg(all(feature = "2d", feature = "3d"))]
use rapier2d as _;

/// Advanced module for direct Rapier access.
///
/// **Warning**: These types are from the underlying physics engine and may
/// change between minor versions. Use the high-level vibe-physics types
/// when possible.
pub mod advanced {

    #[cfg(all(feature = "2d", not(feature = "3d")))]
    pub use rapier2d;
    #[cfg(feature = "3d")]
    pub use rapier3d;
}

mod changes;
#[cfg(feature = "3d")]
mod character;
mod components;
mod config;
mod events;
mod modifiers;
mod place;
mod plugin;
mod query;
mod shape;
mod step;
mod step_poses;
mod sync;
mod systems;
mod world;

pub mod prelude {
    //! Convenient re-exports for common usage.

    pub use crate::changes::{sync_changed_transforms, sync_changed_velocities};
    #[cfg(feature = "3d")]
    pub use crate::character::{
        move_characters, CharacterController, CharacterMotion, CharacterState,
    };
    pub use crate::components::*;
    pub use crate::config::PhysicsConfig;
    pub use crate::events::*;
    pub use crate::modifiers::{sync_body_modifiers, sync_collision_groups};
    pub use crate::plugin::{PhysicsPlugin, PhysicsPluginWithConfig};
    pub use crate::query::{QueryFilter, RayHit, ShapeHit};
    pub use crate::step::physics_step;
    pub use crate::sync::{sync_new_bodies, sync_new_colliders, sync_removed_bodies};
    pub use crate::systems::{apply_forces, sync_transforms_to_ecs, sync_velocities_from_rapier};
    pub use crate::world::PhysicsWorld;
}

pub use changes::{sync_changed_transforms, sync_changed_velocities};
#[cfg(feature = "3d")]
pub use character::{move_characters, CharacterController, CharacterMotion, CharacterState};
pub use components::*;
pub use config::*;
pub use events::*;
pub use modifiers::{sync_body_modifiers, sync_collision_groups};
pub use plugin::*;
pub use query::{QueryFilter, RayHit, ShapeHit};
pub use step::physics_step;
pub use sync::*;
pub use systems::*;
pub use world::*;

/// Compiles the code samples of the README, which are for 3D.
#[cfg(all(doctest, feature = "3d"))]
#[doc = include_str!("../README.md")]
mod readme {}
