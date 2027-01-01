//! Reads the gamepads of the machine (REQ-INPUT-021).

/// Lets the window loop ask for what the gamepads did. A program without a window does not
/// ask, and opens no device.
#[cfg(any(not(feature = "gamepad"), target_arch = "wasm32"))]
pub(crate) fn install(_: &mut vibe_core::World) {}

#[cfg(all(feature = "gamepad", not(target_arch = "wasm32")))]
pub(crate) use device::install;

#[cfg(all(feature = "gamepad", not(target_arch = "wasm32")))]
mod device;
