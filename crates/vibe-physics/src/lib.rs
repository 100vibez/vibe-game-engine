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

// Re-export rapier for advanced usage
#[cfg(feature = "2d")]
pub use rapier2d as rapier;
#[cfg(feature = "3d")]
pub use rapier3d as rapier;

mod components;
mod config;
mod convert;
mod events;
mod plugin;
mod systems;
mod world;

pub mod prelude {
    //! Convenient re-exports for common usage.

    pub use crate::components::*;
    pub use crate::config::{PhysicsConfig, PhysicsTimestep};
    pub use crate::events::*;
    pub use crate::plugin::{PhysicsPlugin, PhysicsPluginWithConfig};
    pub use crate::systems::{
        apply_forces, physics_step, sync_new_bodies, sync_new_colliders, sync_removed_bodies,
        sync_transforms_to_ecs, sync_velocities_from_rapier,
    };
    pub use crate::world::{PhysicsWorld, RayHit};
}

pub use components::*;
pub use config::*;
pub use convert::*;
pub use events::*;
pub use plugin::*;
pub use systems::*;
pub use world::*;
