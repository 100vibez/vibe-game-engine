//! Mouse input handling.

use bevy_ecs::prelude::*;
use std::collections::HashMap;

/// Represents mouse buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    /// Left mouse button.
    Left,
    /// Right mouse button.
    Right,
    /// Middle mouse button (wheel click).
    Middle,
    /// Other mouse button with a numeric identifier.
    Other(u16),
}

impl From<winit::event::MouseButton> for MouseButton {
    fn from(button: winit::event::MouseButton) -> Self {
        match button {
            winit::event::MouseButton::Left => MouseButton::Left,
            winit::event::MouseButton::Right => MouseButton::Right,
            winit::event::MouseButton::Middle => MouseButton::Middle,
            winit::event::MouseButton::Back => MouseButton::Other(3),
            winit::event::MouseButton::Forward => MouseButton::Other(4),
            winit::event::MouseButton::Other(id) => MouseButton::Other(id),
        }
    }
}

/// Tracks the state of a mouse button.
#[derive(Debug, Clone, Copy, Default)]
pub struct ButtonState {
    /// Whether the button is currently pressed.
    pub pressed: bool,
    /// Whether the button was just pressed this frame.
    pub just_pressed: bool,
    /// Whether the button was just released this frame.
    pub just_released: bool,
}

/// Mouse input resource.
///
/// Tracks mouse position, movement, scroll, and button states.
#[derive(Debug, Clone, Resource)]
pub struct Mouse {
    /// Current cursor position in pixels (x, y).
    position: (f32, f32),
    /// Movement since last frame (`delta_x`, `delta_y`).
    delta: (f32, f32),
    /// Scroll wheel delta since last frame (x, y).
    scroll_delta: (f32, f32),
    /// State of each mouse button.
    buttons: HashMap<MouseButton, ButtonState>,
}

impl Default for Mouse {
    fn default() -> Self {
        Self::new()
    }
}

impl Mouse {
    /// Creates a new Mouse resource with default values.
    #[must_use]
    pub fn new() -> Self {
        Self {
            position: (0.0, 0.0),
            delta: (0.0, 0.0),
            scroll_delta: (0.0, 0.0),
            buttons: HashMap::new(),
        }
    }

    /// Returns the current cursor position in pixels.
    #[must_use]
    pub fn position(&self) -> (f32, f32) {
        self.position
    }

    /// Returns the mouse movement delta since the last frame.
    #[must_use]
    pub fn delta(&self) -> (f32, f32) {
        self.delta
    }

    /// Returns the scroll wheel delta since the last frame.
    #[must_use]
    pub fn scroll(&self) -> (f32, f32) {
        self.scroll_delta
    }

    /// Returns whether the specified button is currently pressed.
    #[must_use]
    pub fn pressed(&self, button: MouseButton) -> bool {
        self.buttons.get(&button).is_some_and(|state| state.pressed)
    }

    /// Returns whether the specified button was just pressed this frame.
    #[must_use]
    pub fn just_pressed(&self, button: MouseButton) -> bool {
        self.buttons
            .get(&button)
            .is_some_and(|state| state.just_pressed)
    }

    /// Returns whether the specified button was just released this frame.
    #[must_use]
    pub fn just_released(&self, button: MouseButton) -> bool {
        self.buttons
            .get(&button)
            .is_some_and(|state| state.just_released)
    }

    /// Updates the mouse position and calculates movement delta.
    pub fn process_motion(&mut self, x: f32, y: f32) {
        self.delta = (x - self.position.0, y - self.position.1);
        self.position = (x, y);
    }

    /// Processes a mouse button event.
    pub fn process_button(&mut self, button: MouseButton, pressed: bool) {
        let state = self.buttons.entry(button).or_default();

        if pressed && !state.pressed {
            // Button was just pressed
            state.pressed = true;
            state.just_pressed = true;
            state.just_released = false;
        } else if !pressed && state.pressed {
            // Button was just released
            state.pressed = false;
            state.just_pressed = false;
            state.just_released = true;
        }
    }

    /// Processes a scroll event.
    pub fn process_scroll(&mut self, delta_x: f32, delta_y: f32) {
        self.scroll_delta.0 += delta_x;
        self.scroll_delta.1 += delta_y;
    }

    /// Clears per-frame state (delta, `scroll_delta`, `just_pressed`, `just_released`).
    ///
    /// This should be called at the end of each frame to prepare for the next frame.
    pub fn clear_frame_state(&mut self) {
        self.delta = (0.0, 0.0);
        self.scroll_delta = (0.0, 0.0);

        for state in self.buttons.values_mut() {
            state.just_pressed = false;
            state.just_released = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mouse_default() {
        let mouse = Mouse::default();
        assert_eq!(mouse.position(), (0.0, 0.0));
        assert_eq!(mouse.delta(), (0.0, 0.0));
        assert_eq!(mouse.scroll(), (0.0, 0.0));
    }

    #[test]
    fn test_mouse_position_and_delta() {
        let mut mouse = Mouse::new();

        // Initial motion
        mouse.process_motion(100.0, 200.0);
        assert_eq!(mouse.position(), (100.0, 200.0));
        assert_eq!(mouse.delta(), (100.0, 200.0));

        // Move again
        mouse.process_motion(150.0, 250.0);
        assert_eq!(mouse.position(), (150.0, 250.0));
        assert_eq!(mouse.delta(), (50.0, 50.0));

        // Clear frame state
        mouse.clear_frame_state();
        assert_eq!(mouse.delta(), (0.0, 0.0));
        assert_eq!(mouse.position(), (150.0, 250.0)); // Position should remain
    }

    #[test]
    fn test_mouse_button_press_release() {
        let mut mouse = Mouse::new();

        // Initially not pressed
        assert!(!mouse.pressed(MouseButton::Left));
        assert!(!mouse.just_pressed(MouseButton::Left));
        assert!(!mouse.just_released(MouseButton::Left));

        // Press button
        mouse.process_button(MouseButton::Left, true);
        assert!(mouse.pressed(MouseButton::Left));
        assert!(mouse.just_pressed(MouseButton::Left));
        assert!(!mouse.just_released(MouseButton::Left));

        // Clear frame state (just_pressed should clear, but pressed remains)
        mouse.clear_frame_state();
        assert!(mouse.pressed(MouseButton::Left));
        assert!(!mouse.just_pressed(MouseButton::Left));
        assert!(!mouse.just_released(MouseButton::Left));

        // Release button
        mouse.process_button(MouseButton::Left, false);
        assert!(!mouse.pressed(MouseButton::Left));
        assert!(!mouse.just_pressed(MouseButton::Left));
        assert!(mouse.just_released(MouseButton::Left));

        // Clear frame state
        mouse.clear_frame_state();
        assert!(!mouse.pressed(MouseButton::Left));
        assert!(!mouse.just_pressed(MouseButton::Left));
        assert!(!mouse.just_released(MouseButton::Left));
    }

    #[test]
    fn test_mouse_button_held() {
        let mut mouse = Mouse::new();

        // Press button
        mouse.process_button(MouseButton::Right, true);
        assert!(mouse.pressed(MouseButton::Right));
        assert!(mouse.just_pressed(MouseButton::Right));

        // Clear frame state
        mouse.clear_frame_state();
        assert!(mouse.pressed(MouseButton::Right));
        assert!(!mouse.just_pressed(MouseButton::Right));

        // Process same button as pressed again (already held)
        mouse.process_button(MouseButton::Right, true);
        assert!(mouse.pressed(MouseButton::Right));
        assert!(!mouse.just_pressed(MouseButton::Right)); // Should not trigger just_pressed
    }

    #[test]
    fn test_mouse_scroll() {
        let mut mouse = Mouse::new();

        // Process scroll events
        mouse.process_scroll(1.0, 2.0);
        assert_eq!(mouse.scroll(), (1.0, 2.0));

        // Accumulate scroll
        mouse.process_scroll(0.5, -1.0);
        assert_eq!(mouse.scroll(), (1.5, 1.0));

        // Clear frame state
        mouse.clear_frame_state();
        assert_eq!(mouse.scroll(), (0.0, 0.0));
    }

    #[test]
    fn test_mouse_multiple_buttons() {
        let mut mouse = Mouse::new();

        // Press multiple buttons
        mouse.process_button(MouseButton::Left, true);
        mouse.process_button(MouseButton::Right, true);

        assert!(mouse.pressed(MouseButton::Left));
        assert!(mouse.pressed(MouseButton::Right));
        assert!(!mouse.pressed(MouseButton::Middle));

        // Release one button
        mouse.process_button(MouseButton::Left, false);
        assert!(!mouse.pressed(MouseButton::Left));
        assert!(mouse.pressed(MouseButton::Right));
    }

    #[test]
    fn test_mouse_button_conversion() {
        assert_eq!(
            MouseButton::from(winit::event::MouseButton::Left),
            MouseButton::Left
        );
        assert_eq!(
            MouseButton::from(winit::event::MouseButton::Right),
            MouseButton::Right
        );
        assert_eq!(
            MouseButton::from(winit::event::MouseButton::Middle),
            MouseButton::Middle
        );
        assert_eq!(
            MouseButton::from(winit::event::MouseButton::Back),
            MouseButton::Other(3)
        );
        assert_eq!(
            MouseButton::from(winit::event::MouseButton::Forward),
            MouseButton::Other(4)
        );
        assert_eq!(
            MouseButton::from(winit::event::MouseButton::Other(10)),
            MouseButton::Other(10)
        );
    }

    #[test]
    fn test_mouse_button_hash() {
        use std::collections::HashSet;

        let mut set = HashSet::new();
        set.insert(MouseButton::Left);
        set.insert(MouseButton::Right);
        set.insert(MouseButton::Middle);
        set.insert(MouseButton::Other(5));

        assert!(set.contains(&MouseButton::Left));
        assert!(set.contains(&MouseButton::Other(5)));
        assert!(!set.contains(&MouseButton::Other(6)));
    }
}
