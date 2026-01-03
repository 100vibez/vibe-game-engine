//! Core engine functionality for Vibe.
//!
//! This crate provides the foundation of the Vibe game engine, including:
//! - ECS (Entity-Component-System) integration via `bevy_ecs`
//! - Application lifecycle and plugin system
//! - Game loop and window management
//! - Time management and fixed timestep updates
//! - Transform hierarchy system with automatic propagation
//! - Core components and resources
//!
//! # Getting Started
//!
//! The main entry point is the [`App`] struct, which manages the ECS world
//! and schedule. Add the [`CorePlugin`] to get essential engine systems:
//!
//! ```no_run
//! use vibe_core::{App, CorePlugin, WindowConfig};
//!
//! fn main() {
//!     let mut app = App::new();
//!     app.add_plugin(CorePlugin)
//!        .insert_resource(WindowConfig {
//!            title: "My Game".to_string(),
//!            width: 1920,
//!            height: 1080,
//!            resizable: true,
//!            vsync: true,
//!        });
//!     app.run();
//! }
//! ```

// Module declarations
mod app;
mod core_plugin;
pub mod plugin;
pub mod systems;
mod time;
mod window;
mod window_handle;

pub mod components;

// Re-export public API
pub use app::{App, PendingResize};
pub use components::{
    Children, ChildrenIds, EntityId, GlobalTransform, Name, Parent, ParentId, Transform,
};
pub use core_plugin::CorePlugin;
pub use plugin::Plugin;
pub use time::Time;
pub use window::WindowConfig;
pub use window_handle::WindowHandle;

// Re-export bevy_ecs types needed for custom systems
pub use bevy_ecs::world::World;

// uuid is used internally, exposed through vibe_engine::advanced
pub(crate) use uuid;

/// Version information for the core crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
