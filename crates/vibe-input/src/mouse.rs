//! Mouse input handling.

use std::collections::{HashMap, HashSet};
use vibe_core::MouseButton;

/// Tracks the state of a mouse button.
#[derive(Debug, Clone, Copy, Default)]
pub struct ButtonState {
    /// Whether the button is currently pressed.
    pub pressed: bool,
    /// Whether the button went down in this frame. It may be up again already.
    pub just_pressed: bool,
    /// Whether the button went up in this frame. It may be down again already.
    pub just_released: bool,
}

/// Mouse input resource.
///
/// Tracks mouse position, movement, scroll, and button states.
#[derive(Debug, Clone)]
pub struct Mouse {
    /// Current cursor position in pixels (x, y).
    position: (f32, f32),
    /// Whether the next motion can be measured from `position`: false until the first motion,
    /// and after the cursor entered or left the window.
    position_known: bool,
    /// Sum of the cursor movements of this frame (`delta_x`, `delta_y`).
    delta: (f32, f32),
    /// Sum of the motion that the device reported in this frame (x, y).
    raw_delta: (f32, f32),
    /// Scroll wheel delta since last frame (x, y).
    scroll_delta: (f32, f32),
    /// State of each mouse button.
    buttons: HashMap<MouseButton, ButtonState>,
    /// The buttons that something took in this frame, such as a menu that is shown.
    taken: HashSet<MouseButton>,
    /// Whether every button, the motion and the wheel are taken in this frame.
    all_taken: bool,
}
vibe_core::resource!(Mouse);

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
            position_known: false,
            delta: (0.0, 0.0),
            raw_delta: (0.0, 0.0),
            scroll_delta: (0.0, 0.0),
            buttons: HashMap::new(),
            taken: HashSet::new(),
            all_taken: false,
        }
    }

    /// Returns the current cursor position in pixels.
    #[must_use]
    pub fn position(&self) -> (f32, f32) {
        self.position
    }

    /// Returns how far the cursor moved in this frame, in pixels: the sum of its movements.
    ///
    /// The first position after the start, and the first one after the cursor entered the
    /// window, is not a movement: there is no earlier position to measure it from.
    ///
    /// It follows the cursor, so it is zero while the cursor cannot move: at the edge of the
    /// screen, or while the window holds it in place. [`Self::raw_delta`] does not stop there.
    #[must_use]
    pub fn delta(&self) -> (f32, f32) {
        self.unless_taken(self.delta)
    }

    /// Returns how far the mouse itself moved in this frame, as the device measured it: the
    /// sum of its motion, to the right and down.
    ///
    /// It does not depend on the cursor, so it suits a camera that turns with the mouse. The
    /// unit is that of the device, not pixels, and differs between devices and systems. For
    /// anything that follows the cursor, use [`Self::delta`].
    #[must_use]
    pub fn raw_delta(&self) -> (f32, f32) {
        self.unless_taken(self.raw_delta)
    }

    /// Returns the scroll wheel delta since the last frame.
    #[must_use]
    pub fn scroll(&self) -> (f32, f32) {
        self.unless_taken(self.scroll_delta)
    }

    /// Returns whether the specified button is currently pressed.
    ///
    /// A button that was taken in this frame ([`Self::take`]) reads as up.
    #[must_use]
    pub fn pressed(&self, button: MouseButton) -> bool {
        self.state(button).is_some_and(|state| state.pressed)
    }

    /// Returns whether the specified button was just pressed this frame.
    #[must_use]
    pub fn just_pressed(&self, button: MouseButton) -> bool {
        self.state(button).is_some_and(|state| state.just_pressed)
    }

    /// Returns whether the specified button was just released this frame.
    #[must_use]
    pub fn just_released(&self, button: MouseButton) -> bool {
        self.state(button).is_some_and(|state| state.just_released)
    }

    /// Takes a button for the rest of this frame: the systems that run after read it as up,
    /// not pressed and not released. A menu that is shown takes the buttons that it uses, so
    /// that the game does not also act on them (REQ-UI-004). The button is back in the next
    /// frame.
    pub fn take(&mut self, button: MouseButton) {
        self.taken.insert(button);
    }

    /// Takes every button, the motion and the wheel for the rest of this frame: the deltas
    /// read as zero. The position of the cursor stays as it is.
    pub fn take_all(&mut self) {
        self.all_taken = true;
    }

    /// Whether a button was taken in this frame.
    #[must_use]
    pub fn is_taken(&self, button: MouseButton) -> bool {
        self.all_taken || self.taken.contains(&button)
    }

    /// The state of a button that was not taken.
    fn state(&self, button: MouseButton) -> Option<&ButtonState> {
        if self.is_taken(button) {
            return None;
        }
        self.buttons.get(&button)
    }

    /// A delta, or zero when everything is taken.
    fn unless_taken(&self, delta: (f32, f32)) -> (f32, f32) {
        if self.all_taken {
            return (0.0, 0.0);
        }
        delta
    }

    /// Updates the cursor position and adds the movement to the delta of the frame.
    pub fn process_motion(&mut self, x: f32, y: f32) {
        if self.position_known {
            self.delta.0 += x - self.position.0;
            self.delta.1 += y - self.position.1;
        }
        self.position = (x, y);
        self.position_known = true;
    }

    /// Notes that the cursor entered or left the window. Where it comes in has nothing to do
    /// with where it was, so the next motion adds nothing to the delta.
    pub fn process_enter_or_leave(&mut self) {
        self.position_known = false;
    }

    /// Adds motion that the device reported to the raw delta of the frame. The cursor
    /// position and its delta stay as they are.
    pub fn process_raw_motion(&mut self, x: f32, y: f32) {
        self.raw_delta.0 += x;
        self.raw_delta.1 += y;
    }

    /// Processes a mouse button event.
    pub fn process_button(&mut self, button: MouseButton, pressed: bool) {
        let state = self.buttons.entry(button).or_default();

        if pressed && !state.pressed {
            // Button was just pressed
            state.pressed = true;
            state.just_pressed = true;
        } else if !pressed && state.pressed {
            // Button was just released
            state.pressed = false;
            state.just_released = true;
        }
    }

    /// Releases every button that is down, as if each had been released in this frame.
    ///
    /// The input systems call it when the window loses the focus.
    pub fn release_all(&mut self) {
        for state in self.buttons.values_mut() {
            if state.pressed {
                state.pressed = false;
                state.just_released = true;
            }
        }
    }

    /// Processes a scroll event.
    pub fn process_scroll(&mut self, delta_x: f32, delta_y: f32) {
        self.scroll_delta.0 += delta_x;
        self.scroll_delta.1 += delta_y;
    }

    /// Clears per-frame state (delta, `raw_delta`, `scroll_delta`, `just_pressed`, `just_released`),
    /// and gives back what was taken.
    ///
    /// This should be called at the end of each frame to prepare for the next frame.
    pub fn clear_frame_state(&mut self) {
        self.delta = (0.0, 0.0);
        self.raw_delta = (0.0, 0.0);
        self.scroll_delta = (0.0, 0.0);

        for state in self.buttons.values_mut() {
            state.just_pressed = false;
            state.just_released = false;
        }
        self.taken.clear();
        self.all_taken = false;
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

        // The first motion has no earlier position to measure from
        mouse.process_motion(100.0, 200.0);
        assert_eq!(mouse.position(), (100.0, 200.0));
        assert_eq!(mouse.delta(), (0.0, 0.0));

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
    fn req_input_002_the_delta_is_the_sum_of_the_motions_of_a_frame() {
        let mut mouse = Mouse::new();
        mouse.process_motion(10.0, 20.0);
        mouse.clear_frame_state();

        // +1, +2 and +3 to the right, and as much up.
        mouse.process_motion(11.0, 19.0);
        mouse.process_motion(13.0, 17.0);
        mouse.process_motion(16.0, 14.0);
        assert_eq!(mouse.delta(), (6.0, -6.0));

        mouse.clear_frame_state();
        assert_eq!(mouse.delta(), (0.0, 0.0));
    }

    #[test]
    fn req_input_002_the_first_motion_after_creation_gives_no_delta() {
        let mut mouse = Mouse::new();
        mouse.process_motion(100.0, 200.0);
        assert_eq!(mouse.position(), (100.0, 200.0));
        assert_eq!(mouse.delta(), (0.0, 0.0));
    }

    #[test]
    fn req_input_003_the_raw_delta_is_the_sum_of_the_motion_of_a_frame() {
        let mut mouse = Mouse::new();
        mouse.process_raw_motion(1.0, -1.0);
        mouse.process_raw_motion(2.5, -4.0);
        assert_eq!(mouse.raw_delta(), (3.5, -5.0));

        mouse.clear_frame_state();
        assert_eq!(mouse.raw_delta(), (0.0, 0.0));
    }

    #[test]
    fn req_input_003_the_raw_delta_and_the_cursor_delta_are_separate() {
        let mut mouse = Mouse::new();
        mouse.process_motion(10.0, 10.0);
        mouse.process_motion(14.0, 10.0);
        mouse.process_raw_motion(9.0, 0.0);

        assert_eq!(mouse.position(), (14.0, 10.0));
        assert_eq!(mouse.delta(), (4.0, 0.0));
        assert_eq!(mouse.raw_delta(), (9.0, 0.0));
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
    fn req_input_004_release_all_releases_the_buttons_that_are_down() {
        let mut mouse = Mouse::new();
        mouse.process_button(MouseButton::Left, true);
        mouse.process_button(MouseButton::Right, true);
        mouse.process_button(MouseButton::Right, false);
        mouse.clear_frame_state();

        mouse.release_all();

        assert!(!mouse.pressed(MouseButton::Left));
        assert!(mouse.just_released(MouseButton::Left));
        // It was up already.
        assert!(!mouse.just_released(MouseButton::Right));
    }

    #[test]
    fn req_input_005_a_click_within_a_frame_shows_as_pressed_and_released() {
        let mut mouse = Mouse::new();
        mouse.process_button(MouseButton::Left, true);
        mouse.process_button(MouseButton::Left, false);

        assert!(mouse.just_pressed(MouseButton::Left));
        assert!(mouse.just_released(MouseButton::Left));
        assert!(!mouse.pressed(MouseButton::Left));

        mouse.clear_frame_state();
        assert!(!mouse.just_pressed(MouseButton::Left));
        assert!(!mouse.just_released(MouseButton::Left));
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
