//! Core engine functionality for Vibe.
//!
//! This crate provides the foundation of the Vibe game engine, including:
//! - The entity component system of the engine, in [`ecs`]
//! - Application lifecycle and plugin system
//! - Game loop and window management
//! - Time management: the time of a frame and the time since the start
//! - Transform hierarchy system with automatic propagation
//! - Core components and resources
//!
//! # Getting Started
//!
//! The main entry point is the [`App`] struct, which manages the ECS world
//! and schedule. Add the [`CorePlugin`] to get essential engine systems:
//!
//! ```no_run
//! use vibe_core::{App, CorePlugin, WindowConfig, WindowTheme};
//!
//! let mut app = App::new();
//! app.add_plugin(CorePlugin)
//!    .insert_resource(WindowConfig {
//!        title: "My Game".to_string(),
//!        width: 1920,
//!        height: 1080,
//!        resizable: true,
//!        vsync: true,
//!        theme: WindowTheme::System,
//!    });
//! app.run();
//! ```

// Module declarations
mod app;
mod clock;
mod core_plugin;
mod cursor_grab;
pub mod ecs;
mod end_request;
mod events;
mod fixed_time;
mod frame;
mod gamepad;
mod input_gate;
mod key_code;
pub mod plugin;
mod step_poses;
pub mod systems;
mod time;
mod window;
mod window_handle;
mod window_loop;
mod window_report;
mod world_clock;

pub mod components;

// Re-export public API
pub use app::{App, PendingResize};
pub use clock::{hold_time, Clock};
pub use components::{
    Children, ChildrenIds, EntityId, GlobalTransform, Name, Parent, ParentId, Transform,
};
pub use core_plugin::CorePlugin;
pub use cursor_grab::CursorGrab;
pub use end_request::EndRequest;
pub use fixed_time::FixedTime;
pub use frame::{Phase, PhysicsSystems, StartOfFrame, WindowInput};
pub use gamepad::{GamepadAxis, GamepadButton, GamepadChange};
pub use input_gate::{InputGate, InputPoll, InputRoute};
pub use key_code::KeyCode;
pub use plugin::Plugin;
pub use step_poses::{Pose, StepPoses};
pub use time::Time;
pub use window::{WindowConfig, WindowTheme};
pub use window_handle::WindowHandle;
pub use window_report::{InputSource, MouseButton, ScrollUnit, TouchPhase, WindowReport};
pub use world_clock::WorldClock;

pub use crate::ecs::World;
pub use vibe_ecs::{component, event, resource, system_group};

// uuid is used internally, exposed through vibe_engine::advanced

/// Version information for the core crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Compiles the code samples of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
