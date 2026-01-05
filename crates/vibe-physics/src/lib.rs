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

// Physics code commonly uses these patterns
#![allow(
    clippy::needless_pass_by_value,         // ECS system parameters
    clippy::too_many_arguments,             // physics setup requires many params
    clippy::cast_precision_loss,            // physics uses f64/f32 conversions
    clippy::struct_excessive_bools,         // physics state flags
    clippy::uninlined_format_args,          // clarity in debug output
    clippy::must_use_candidate,             // not all returns need #[must_use]
    clippy::redundant_closure_for_method_calls
)]
#![cfg_attr(not(any(feature = "2d", feature = "3d")), allow(unused))]

// Ensure exactly one dimension is enabled (2D and 3D are mutually exclusive)
#[cfg(not(any(feature = "2d", feature = "3d")))]
compile_error!("Either feature \"2d\" or \"3d\" must be enabled for vibe-physics");

#[cfg(all(feature = "2d", feature = "3d"))]
compile_error!(
    "Features \"2d\" and \"3d\" are mutually exclusive. \
     Please enable only one. For 2D: default-features = false, features = [\"2d\"]. \
     For 3D: use default features or features = [\"3d\"]."
);

// Internal rapier re-export (use advanced module for direct access)
#[cfg(feature = "2d")]
pub(crate) use rapier2d as rapier;

/// Advanced module for direct Rapier access.
///
/// **Warning**: These types are from the underlying physics engine and may
/// change between minor versions. Use the high-level vibe-physics types
/// when possible.
pub mod advanced {
    //! Direct access to Rapier physics engine types.

    #[cfg(feature = "2d")]
    pub use rapier2d;
    #[cfg(feature = "3d")]
    pub use rapier3d;
}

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
