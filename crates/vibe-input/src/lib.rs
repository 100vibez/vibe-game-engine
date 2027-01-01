//! Input handling for Vibe.
//!
//! This crate provides unified input handling across platforms including:
//! - Keyboard input
//! - Mouse and pointer input
//! - Touch input for mobile devices
//! - Gamepads: sticks and triggers with a dead zone, and buttons ([`Gamepads`])
//! - Named actions that are pressed or have a value, and their bindings read from a file
//! - The cursor held in the window for a camera that turns with the mouse ([`CursorGrab`])
//! - Input recorded frame by frame and played again with a fixed time step
//!   ([`InputRecorder`], [`InputPlayer`])

// Module declarations
pub mod action;
mod action_value;
mod bindings_file;
pub mod gamepad;
mod gamepad_layout;
mod gamepad_line;
mod gamepad_source;
pub mod keyboard;
mod live;
mod loads;
pub mod mouse;
mod player;
mod recorder;
mod recording;
mod systems;
pub mod touch;

// Re-export commonly used types
pub use action::{ActionBindings, InputActions, InputBinding};
pub use bindings_file::BindingsError;
pub use gamepad::{DeadZone, Gamepad, Gamepads, Stick};
pub use gamepad_layout::GamepadLayout;
pub use keyboard::{KeyState, Keyboard};
pub use loads::{InputLoads, InputVisit};
pub use mouse::{ButtonState, Mouse};
pub use player::InputPlayer;
pub use recorder::{InputRecorder, StepsWait};
pub use recording::{InputRecording, RecordingError};
pub use systems::InputPlugin;
pub use touch::{Touch, Touches};
// The types of keys, buttons and touches are those of the window reports.
pub use vibe_core::{
    CursorGrab, GamepadAxis, GamepadButton, GamepadChange, KeyCode, MouseButton, TouchPhase,
    WindowReport,
};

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
