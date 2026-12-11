//! Keyboard input handling for Vibe game engine.
//!
//! This module provides keyboard input state tracking and management.

use std::collections::HashMap;
use vibe_core::KeyCode;

/// Tracks the state of a single key.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyState {
    /// Whether the key is currently pressed.
    pub pressed: bool,
    /// Whether the key went down in this frame. It may be up again already.
    pub just_pressed: bool,
    /// Whether the key went up in this frame. It may be down again already.
    pub just_released: bool,
}

/// Keyboard input resource for tracking key states.
///
/// [`InputPlugin`](crate::InputPlugin) adds it, with the system that writes it in each frame
/// from what the window reported.
#[derive(Debug, Default)]
pub struct Keyboard {
    /// Map of key codes to their current state.
    key_states: HashMap<KeyCode, KeyState>,
}
vibe_core::resource!(Keyboard);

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
        } else if !pressed && state.pressed {
            // Key was just released
            state.pressed = false;
            state.just_released = true;
        }
    }

    /// Releases every key that is down, as if each had been released in this frame.
    ///
    /// The input systems call it when the window loses the focus, because the window is then
    /// not told about the release of a key.
    pub fn release_all(&mut self) {
        for state in self.key_states.values_mut() {
            if state.pressed {
                state.pressed = false;
                state.just_released = true;
            }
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
    fn req_input_004_release_all_releases_the_keys_that_are_down() {
        let mut keyboard = Keyboard::new();
        keyboard.process_key_event(KeyCode::W, true);
        keyboard.process_key_event(KeyCode::ShiftLeft, true);
        keyboard.process_key_event(KeyCode::A, true);
        keyboard.process_key_event(KeyCode::A, false);
        keyboard.clear_just_states();

        keyboard.release_all();

        for key in [KeyCode::W, KeyCode::ShiftLeft] {
            assert!(!keyboard.pressed(key));
            assert!(keyboard.just_released(key));
        }
        // It was up already.
        assert!(!keyboard.just_released(KeyCode::A));
    }

    #[test]
    fn req_input_005_a_tap_within_a_frame_shows_as_pressed_and_released() {
        let mut keyboard = Keyboard::new();
        keyboard.process_key_event(KeyCode::Space, true);
        keyboard.process_key_event(KeyCode::Space, false);

        assert!(keyboard.just_pressed(KeyCode::Space));
        assert!(keyboard.just_released(KeyCode::Space));
        assert!(!keyboard.pressed(KeyCode::Space));

        keyboard.clear_just_states();
        assert!(!keyboard.just_pressed(KeyCode::Space));
        assert!(!keyboard.just_released(KeyCode::Space));
    }

    #[test]
    fn req_input_005_a_release_and_a_new_press_within_a_frame_show_as_both() {
        let mut keyboard = Keyboard::new();
        keyboard.process_key_event(KeyCode::Space, true);
        keyboard.clear_just_states();

        keyboard.process_key_event(KeyCode::Space, false);
        keyboard.process_key_event(KeyCode::Space, true);

        assert!(keyboard.just_released(KeyCode::Space));
        assert!(keyboard.just_pressed(KeyCode::Space));
        assert!(keyboard.pressed(KeyCode::Space));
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
}
