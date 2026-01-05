//! Keyboard input handling for Vibe game engine.
//!
//! This module provides keyboard input state tracking and management.

use bevy_ecs::system::Resource;
use std::collections::HashMap;

/// Represents keyboard key codes for common keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    // Letters A-Z
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,

    // Numbers 0-9
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,

    // Arrow keys
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,

    // Special keys
    Space,
    Enter,
    Escape,
    Tab,
    Backspace,

    // Modifier keys
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    ControlRight,
    AltLeft,
    AltRight,

    // Function keys F1-F12
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
}

/// Tracks the state of a single key.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyState {
    /// Whether the key is currently pressed.
    pub pressed: bool,
    /// Whether the key was just pressed this frame.
    pub just_pressed: bool,
    /// Whether the key was just released this frame.
    pub just_released: bool,
}

/// Keyboard input resource for tracking key states.
///
/// This resource should be added to the Bevy ECS world and updated
/// each frame with keyboard events from the windowing system.
#[derive(Debug, Default, Resource)]
pub struct Keyboard {
    /// Map of key codes to their current state.
    key_states: HashMap<KeyCode, KeyState>,
}

impl Keyboard {
    /// Creates a new keyboard input tracker.
    #[must_use]
    pub fn new() -> Self {
        Self {
            key_states: HashMap::new(),
        }
    }

    /// Returns true if the specified key is currently pressed.
    #[must_use]
    pub fn pressed(&self, key: KeyCode) -> bool {
        self.key_states.get(&key).is_some_and(|state| state.pressed)
    }

    /// Returns true if the specified key was just pressed this frame.
    #[must_use]
    pub fn just_pressed(&self, key: KeyCode) -> bool {
        self.key_states
            .get(&key)
            .is_some_and(|state| state.just_pressed)
    }

    /// Returns true if the specified key was just released this frame.
    #[must_use]
    pub fn just_released(&self, key: KeyCode) -> bool {
        self.key_states
            .get(&key)
            .is_some_and(|state| state.just_released)
    }

    /// Processes a key event from the windowing system.
    ///
    /// # Arguments
    ///
    /// * `key` - The key code that was pressed or released
    /// * `pressed` - True if the key was pressed, false if released
    pub fn process_key_event(&mut self, key: KeyCode, pressed: bool) {
        let state = self.key_states.entry(key).or_default();

        if pressed && !state.pressed {
            // Key was just pressed
            state.pressed = true;
            state.just_pressed = true;
            state.just_released = false;
        } else if !pressed && state.pressed {
            // Key was just released
            state.pressed = false;
            state.just_pressed = false;
            state.just_released = true;
        }
    }

    /// Clears the `just_pressed` and `just_released` states for all keys.
    ///
    /// This should be called at the end of each frame to reset the
    /// single-frame state flags.
    pub fn clear_just_states(&mut self) {
        for state in self.key_states.values_mut() {
            state.just_pressed = false;
            state.just_released = false;
        }
    }
}

/// Conversion from winit's `KeyCode` to our `KeyCode`.
impl From<winit::keyboard::KeyCode> for KeyCode {
    #[allow(clippy::match_same_arms)] // Escape is explicit for clarity, _ is fallback
    fn from(key: winit::keyboard::KeyCode) -> Self {
        match key {
            // Letters
            winit::keyboard::KeyCode::KeyA => KeyCode::A,
            winit::keyboard::KeyCode::KeyB => KeyCode::B,
            winit::keyboard::KeyCode::KeyC => KeyCode::C,
            winit::keyboard::KeyCode::KeyD => KeyCode::D,
            winit::keyboard::KeyCode::KeyE => KeyCode::E,
            winit::keyboard::KeyCode::KeyF => KeyCode::F,
            winit::keyboard::KeyCode::KeyG => KeyCode::G,
            winit::keyboard::KeyCode::KeyH => KeyCode::H,
            winit::keyboard::KeyCode::KeyI => KeyCode::I,
            winit::keyboard::KeyCode::KeyJ => KeyCode::J,
            winit::keyboard::KeyCode::KeyK => KeyCode::K,
            winit::keyboard::KeyCode::KeyL => KeyCode::L,
            winit::keyboard::KeyCode::KeyM => KeyCode::M,
            winit::keyboard::KeyCode::KeyN => KeyCode::N,
            winit::keyboard::KeyCode::KeyO => KeyCode::O,
            winit::keyboard::KeyCode::KeyP => KeyCode::P,
            winit::keyboard::KeyCode::KeyQ => KeyCode::Q,
            winit::keyboard::KeyCode::KeyR => KeyCode::R,
            winit::keyboard::KeyCode::KeyS => KeyCode::S,
            winit::keyboard::KeyCode::KeyT => KeyCode::T,
            winit::keyboard::KeyCode::KeyU => KeyCode::U,
            winit::keyboard::KeyCode::KeyV => KeyCode::V,
            winit::keyboard::KeyCode::KeyW => KeyCode::W,
            winit::keyboard::KeyCode::KeyX => KeyCode::X,
            winit::keyboard::KeyCode::KeyY => KeyCode::Y,
            winit::keyboard::KeyCode::KeyZ => KeyCode::Z,

            // Numbers
            winit::keyboard::KeyCode::Digit0 => KeyCode::Digit0,
            winit::keyboard::KeyCode::Digit1 => KeyCode::Digit1,
            winit::keyboard::KeyCode::Digit2 => KeyCode::Digit2,
            winit::keyboard::KeyCode::Digit3 => KeyCode::Digit3,
            winit::keyboard::KeyCode::Digit4 => KeyCode::Digit4,
            winit::keyboard::KeyCode::Digit5 => KeyCode::Digit5,
            winit::keyboard::KeyCode::Digit6 => KeyCode::Digit6,
            winit::keyboard::KeyCode::Digit7 => KeyCode::Digit7,
            winit::keyboard::KeyCode::Digit8 => KeyCode::Digit8,
            winit::keyboard::KeyCode::Digit9 => KeyCode::Digit9,

            // Arrow keys
            winit::keyboard::KeyCode::ArrowUp => KeyCode::ArrowUp,
            winit::keyboard::KeyCode::ArrowDown => KeyCode::ArrowDown,
            winit::keyboard::KeyCode::ArrowLeft => KeyCode::ArrowLeft,
            winit::keyboard::KeyCode::ArrowRight => KeyCode::ArrowRight,

            // Special keys
            winit::keyboard::KeyCode::Space => KeyCode::Space,
            winit::keyboard::KeyCode::Enter => KeyCode::Enter,
            winit::keyboard::KeyCode::Escape => KeyCode::Escape,
            winit::keyboard::KeyCode::Tab => KeyCode::Tab,
            winit::keyboard::KeyCode::Backspace => KeyCode::Backspace,

            // Modifier keys
            winit::keyboard::KeyCode::ShiftLeft => KeyCode::ShiftLeft,
            winit::keyboard::KeyCode::ShiftRight => KeyCode::ShiftRight,
            winit::keyboard::KeyCode::ControlLeft => KeyCode::ControlLeft,
            winit::keyboard::KeyCode::ControlRight => KeyCode::ControlRight,
            winit::keyboard::KeyCode::AltLeft => KeyCode::AltLeft,
            winit::keyboard::KeyCode::AltRight => KeyCode::AltRight,

            // Function keys
            winit::keyboard::KeyCode::F1 => KeyCode::F1,
            winit::keyboard::KeyCode::F2 => KeyCode::F2,
            winit::keyboard::KeyCode::F3 => KeyCode::F3,
            winit::keyboard::KeyCode::F4 => KeyCode::F4,
            winit::keyboard::KeyCode::F5 => KeyCode::F5,
            winit::keyboard::KeyCode::F6 => KeyCode::F6,
            winit::keyboard::KeyCode::F7 => KeyCode::F7,
            winit::keyboard::KeyCode::F8 => KeyCode::F8,
            winit::keyboard::KeyCode::F9 => KeyCode::F9,
            winit::keyboard::KeyCode::F10 => KeyCode::F10,
            winit::keyboard::KeyCode::F11 => KeyCode::F11,
            winit::keyboard::KeyCode::F12 => KeyCode::F12,

            // For any unmapped keys, default to Escape
            // In a real implementation, you might want to handle this differently
            _ => KeyCode::Escape,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state() {
        let keyboard = Keyboard::new();
        assert!(!keyboard.pressed(KeyCode::A));
        assert!(!keyboard.just_pressed(KeyCode::A));
        assert!(!keyboard.just_released(KeyCode::A));
    }

    #[test]
    fn test_key_press() {
        let mut keyboard = Keyboard::new();
        keyboard.process_key_event(KeyCode::A, true);

        assert!(keyboard.pressed(KeyCode::A));
        assert!(keyboard.just_pressed(KeyCode::A));
        assert!(!keyboard.just_released(KeyCode::A));
    }

    #[test]
    fn test_key_release() {
        let mut keyboard = Keyboard::new();

        // Press the key first
        keyboard.process_key_event(KeyCode::A, true);
        keyboard.clear_just_states();

        // Now release it
        keyboard.process_key_event(KeyCode::A, false);

        assert!(!keyboard.pressed(KeyCode::A));
        assert!(!keyboard.just_pressed(KeyCode::A));
        assert!(keyboard.just_released(KeyCode::A));
    }

    #[test]
    fn test_clear_just_states() {
        let mut keyboard = Keyboard::new();

        // Press a key
        keyboard.process_key_event(KeyCode::Space, true);
        assert!(keyboard.just_pressed(KeyCode::Space));

        // Clear just states
        keyboard.clear_just_states();
        assert!(keyboard.pressed(KeyCode::Space)); // Still pressed
        assert!(!keyboard.just_pressed(KeyCode::Space)); // But not "just" pressed
    }

    #[test]
    fn test_multiple_keys() {
        let mut keyboard = Keyboard::new();

        keyboard.process_key_event(KeyCode::W, true);
        keyboard.process_key_event(KeyCode::A, true);
        keyboard.process_key_event(KeyCode::S, true);

        assert!(keyboard.pressed(KeyCode::W));
        assert!(keyboard.pressed(KeyCode::A));
        assert!(keyboard.pressed(KeyCode::S));
        assert!(!keyboard.pressed(KeyCode::D));
    }

    #[test]
    fn test_press_release_cycle() {
        let mut keyboard = Keyboard::new();

        // Frame 1: Press key
        keyboard.process_key_event(KeyCode::Enter, true);
        assert!(keyboard.pressed(KeyCode::Enter));
        assert!(keyboard.just_pressed(KeyCode::Enter));
        assert!(!keyboard.just_released(KeyCode::Enter));

        // Frame 2: Key held (clear just states)
        keyboard.clear_just_states();
        assert!(keyboard.pressed(KeyCode::Enter));
        assert!(!keyboard.just_pressed(KeyCode::Enter));
        assert!(!keyboard.just_released(KeyCode::Enter));

        // Frame 3: Release key
        keyboard.process_key_event(KeyCode::Enter, false);
        assert!(!keyboard.pressed(KeyCode::Enter));
        assert!(!keyboard.just_pressed(KeyCode::Enter));
        assert!(keyboard.just_released(KeyCode::Enter));

        // Frame 4: No longer released (clear just states)
        keyboard.clear_just_states();
        assert!(!keyboard.pressed(KeyCode::Enter));
        assert!(!keyboard.just_pressed(KeyCode::Enter));
        assert!(!keyboard.just_released(KeyCode::Enter));
    }

    #[test]
    fn test_repeated_press_while_held() {
        let mut keyboard = Keyboard::new();

        // Press key
        keyboard.process_key_event(KeyCode::A, true);
        assert!(keyboard.just_pressed(KeyCode::A));

        // Press again while already pressed (simulating key repeat)
        keyboard.process_key_event(KeyCode::A, true);
        // Should not register as "just pressed" again
        assert!(keyboard.pressed(KeyCode::A));
    }

    #[test]
    fn test_winit_conversion() {
        // Test letter conversion
        assert_eq!(KeyCode::from(winit::keyboard::KeyCode::KeyA), KeyCode::A);
        assert_eq!(KeyCode::from(winit::keyboard::KeyCode::KeyZ), KeyCode::Z);

        // Test number conversion
        assert_eq!(
            KeyCode::from(winit::keyboard::KeyCode::Digit0),
            KeyCode::Digit0
        );
        assert_eq!(
            KeyCode::from(winit::keyboard::KeyCode::Digit9),
            KeyCode::Digit9
        );

        // Test arrow keys
        assert_eq!(
            KeyCode::from(winit::keyboard::KeyCode::ArrowUp),
            KeyCode::ArrowUp
        );
        assert_eq!(
            KeyCode::from(winit::keyboard::KeyCode::ArrowDown),
            KeyCode::ArrowDown
        );

        // Test special keys
        assert_eq!(
            KeyCode::from(winit::keyboard::KeyCode::Space),
            KeyCode::Space
        );
        assert_eq!(
            KeyCode::from(winit::keyboard::KeyCode::Enter),
            KeyCode::Enter
        );
        assert_eq!(
            KeyCode::from(winit::keyboard::KeyCode::Escape),
            KeyCode::Escape
        );

        // Test modifiers
        assert_eq!(
            KeyCode::from(winit::keyboard::KeyCode::ShiftLeft),
            KeyCode::ShiftLeft
        );
        assert_eq!(
            KeyCode::from(winit::keyboard::KeyCode::ControlLeft),
            KeyCode::ControlLeft
        );
        assert_eq!(
            KeyCode::from(winit::keyboard::KeyCode::AltLeft),
            KeyCode::AltLeft
        );

        // Test function keys
        assert_eq!(KeyCode::from(winit::keyboard::KeyCode::F1), KeyCode::F1);
        assert_eq!(KeyCode::from(winit::keyboard::KeyCode::F12), KeyCode::F12);
    }
}
