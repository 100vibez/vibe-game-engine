//! Input handling for Vibe.
//!
//! This crate provides unified input handling across platforms including:
//! - Keyboard input
//! - Mouse and pointer input
//! - Touch input for mobile devices
//! - Input action mapping and bindings

// Module declarations
pub mod action;
pub mod keyboard;
pub mod mouse;
mod systems;
pub mod touch;

// Re-export commonly used types
pub use action::{ActionBindings, InputActions, InputBinding};
pub use keyboard::{KeyState, Keyboard};
pub use mouse::{ButtonState, Mouse};
pub use systems::InputPlugin;
pub use touch::{Touch, Touches};
// The types of keys, buttons and touches are those of the window reports.
pub use vibe_core::{KeyCode, MouseButton, TouchPhase};

/// Version information for the input crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Placeholder struct to ensure the crate compiles.
pub struct InputManager;

impl InputManager {
    /// Creates a new input manager instance.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Default for InputManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Compiles the code samples of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
