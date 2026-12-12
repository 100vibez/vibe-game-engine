//! Input action mapping system.
//!
//! Allows binding multiple input sources (keys, mouse buttons, touch) to named actions.

use std::collections::HashMap;

use crate::{KeyCode, Keyboard, Mouse, MouseButton, Touches};

/// An input binding that can trigger an action.
#[derive(Debug, Clone, PartialEq)]
pub enum InputBinding {
    /// A keyboard key.
    Key(KeyCode),
    /// A mouse button.
    MouseButton(MouseButton),
    /// Any touch input.
    Touch,
}

/// Configuration for a named action with multiple possible bindings.
#[derive(Debug, Clone, Default)]
pub struct ActionBindings {
    /// List of inputs that can trigger this action.
    bindings: Vec<InputBinding>,
}

impl ActionBindings {
    /// Create a new empty action binding.
    #[must_use]
    pub fn new() -> Self {
        Self {
            bindings: Vec::new(),
        }
    }

    /// Add a keyboard key binding.
    #[must_use]
    pub fn with_key(mut self, key: KeyCode) -> Self {
        self.bindings.push(InputBinding::Key(key));
        self
    }

    /// Add a mouse button binding.
    #[must_use]
    pub fn with_mouse_button(mut self, button: MouseButton) -> Self {
        self.bindings.push(InputBinding::MouseButton(button));
        self
    }

    /// Add touch as a binding.
    #[must_use]
    pub fn with_touch(mut self) -> Self {
        self.bindings.push(InputBinding::Touch);
        self
    }

    /// Get all bindings for this action.
    #[must_use]
    pub fn bindings(&self) -> &[InputBinding] {
        &self.bindings
    }
}

/// Input action map resource for named action lookups.
///
/// # Example
///
/// ```
/// use vibe_input::{
///     ActionBindings, InputActions, KeyCode, Keyboard, Mouse, MouseButton, Touches,
/// };
///
/// let mut actions = InputActions::new();
/// actions.add_action(
///     "Jump",
///     ActionBindings::new()
///         .with_key(KeyCode::Space)
///         .with_key(KeyCode::W)
///         .with_mouse_button(MouseButton::Left)
///         .with_touch(),
/// );
///
/// // A system takes these three as resources, which `InputPlugin` writes.
/// let mut keyboard = Keyboard::new();
/// let (mouse, touches) = (Mouse::new(), Touches::new());
/// assert!(!actions.pressed("Jump", &keyboard, &mouse, &touches));
///
/// keyboard.process_key_event(KeyCode::Space, true);
/// assert!(actions.pressed("Jump", &keyboard, &mouse, &touches));
/// ```
#[derive(Default)]
pub struct InputActions {
    actions: HashMap<String, ActionBindings>,
}
vibe_core::resource!(InputActions);

impl InputActions {
    /// Create a new empty input action map.
    #[must_use]
    pub fn new() -> Self {
        Self {
            actions: HashMap::new(),
        }
    }

    /// Add or replace an action with its bindings.
    pub fn add_action(&mut self, name: impl Into<String>, bindings: ActionBindings) {
        self.actions.insert(name.into(), bindings);
    }

    /// Remove an action.
    pub fn remove_action(&mut self, name: &str) {
        self.actions.remove(name);
    }

    /// Whether there is no action.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    /// Get bindings for an action.
    #[must_use]
    pub fn get_bindings(&self, name: &str) -> Option<&ActionBindings> {
        self.actions.get(name)
    }

    /// Check if an action is currently pressed (any binding is active).
    #[must_use]
    pub fn pressed(
        &self,
        name: &str,
        keyboard: &Keyboard,
        mouse: &Mouse,
        touches: &Touches,
    ) -> bool {
        let Some(bindings) = self.actions.get(name) else {
            return false;
        };

        for binding in &bindings.bindings {
            match binding {
                InputBinding::Key(key) => {
                    if keyboard.pressed(*key) {
                        return true;
                    }
                }
                InputBinding::MouseButton(button) => {
                    if mouse.pressed(*button) {
                        return true;
                    }
                }
                InputBinding::Touch => {
                    if touches.is_touching() {
                        return true;
                    }
                }
            }
        }

        false
    }

    /// Check if an action was just pressed this frame.
    #[must_use]
    pub fn just_pressed(
        &self,
        name: &str,
        keyboard: &Keyboard,
        mouse: &Mouse,
        touches: &Touches,
    ) -> bool {
        let Some(bindings) = self.actions.get(name) else {
            return false;
        };

        for binding in &bindings.bindings {
            match binding {
                InputBinding::Key(key) => {
                    if keyboard.just_pressed(*key) {
                        return true;
                    }
                }
                InputBinding::MouseButton(button) => {
                    if mouse.just_pressed(*button) {
                        return true;
                    }
                }
                InputBinding::Touch => {
                    if !touches.just_started().is_empty() {
                        return true;
                    }
                }
            }
        }

        false
    }

    /// Check if an action was just released this frame.
    #[must_use]
    pub fn just_released(
        &self,
        name: &str,
        keyboard: &Keyboard,
        mouse: &Mouse,
        touches: &Touches,
    ) -> bool {
        let Some(bindings) = self.actions.get(name) else {
            return false;
        };

        for binding in &bindings.bindings {
            match binding {
                InputBinding::Key(key) => {
                    if keyboard.just_released(*key) {
                        return true;
                    }
                }
                InputBinding::MouseButton(button) => {
                    if mouse.just_released(*button) {
                        return true;
                    }
                }
                InputBinding::Touch => {
                    if !touches.just_ended().is_empty() {
                        return true;
                    }
                }
            }
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_bindings_builder() {
        let bindings = ActionBindings::new()
            .with_key(KeyCode::Space)
            .with_mouse_button(MouseButton::Left)
            .with_touch();

        assert_eq!(bindings.bindings().len(), 3);
        assert!(bindings
            .bindings()
            .contains(&InputBinding::Key(KeyCode::Space)));
        assert!(bindings
            .bindings()
            .contains(&InputBinding::MouseButton(MouseButton::Left)));
        assert!(bindings.bindings().contains(&InputBinding::Touch));
    }

    #[test]
    fn test_input_actions_add_remove() {
        let mut actions = InputActions::new();

        actions.add_action("Jump", ActionBindings::new().with_key(KeyCode::Space));
        assert!(actions.get_bindings("Jump").is_some());

        actions.remove_action("Jump");
        assert!(actions.get_bindings("Jump").is_none());
    }

    #[test]
    fn test_pressed_with_keyboard() {
        let mut actions = InputActions::new();
        actions.add_action("Jump", ActionBindings::new().with_key(KeyCode::Space));

        let mut keyboard = Keyboard::new();
        let mouse = Mouse::default();
        let touches = Touches::default();

        // Not pressed initially
        assert!(!actions.pressed("Jump", &keyboard, &mouse, &touches));

        // Press the key
        keyboard.process_key_event(KeyCode::Space, true);
        assert!(actions.pressed("Jump", &keyboard, &mouse, &touches));
    }

    #[test]
    fn test_pressed_with_mouse() {
        let mut actions = InputActions::new();
        actions.add_action(
            "Fire",
            ActionBindings::new().with_mouse_button(MouseButton::Left),
        );

        let keyboard = Keyboard::new();
        let mut mouse = Mouse::default();
        let touches = Touches::default();

        // Not pressed initially
        assert!(!actions.pressed("Fire", &keyboard, &mouse, &touches));

        // Press the button
        mouse.process_button(MouseButton::Left, true);
        assert!(actions.pressed("Fire", &keyboard, &mouse, &touches));
    }

    #[test]
    fn test_pressed_with_touch() {
        let mut actions = InputActions::new();
        actions.add_action("Tap", ActionBindings::new().with_touch());

        let keyboard = Keyboard::new();
        let mouse = Mouse::default();
        let mut touches = Touches::default();

        // Not touching initially
        assert!(!actions.pressed("Tap", &keyboard, &mouse, &touches));

        // Start touching
        touches.process_touch(1, (100.0, 100.0), crate::TouchPhase::Started);
        assert!(actions.pressed("Tap", &keyboard, &mouse, &touches));
    }

    #[test]
    fn test_multiple_bindings_any_triggers() {
        let mut actions = InputActions::new();
        actions.add_action(
            "Jump",
            ActionBindings::new()
                .with_key(KeyCode::Space)
                .with_key(KeyCode::W)
                .with_mouse_button(MouseButton::Left),
        );

        let mut keyboard = Keyboard::new();
        let mut mouse = Mouse::default();
        let touches = Touches::default();

        // W key triggers jump
        keyboard.process_key_event(KeyCode::W, true);
        assert!(actions.pressed("Jump", &keyboard, &mouse, &touches));

        // Reset and try mouse
        keyboard.process_key_event(KeyCode::W, false);
        keyboard.clear_just_states();
        assert!(!actions.pressed("Jump", &keyboard, &mouse, &touches));

        mouse.process_button(MouseButton::Left, true);
        assert!(actions.pressed("Jump", &keyboard, &mouse, &touches));
    }

    #[test]
    fn test_nonexistent_action_returns_false() {
        let actions = InputActions::new();
        let keyboard = Keyboard::new();
        let mouse = Mouse::default();
        let touches = Touches::default();

        assert!(!actions.pressed("DoesNotExist", &keyboard, &mouse, &touches));
        assert!(!actions.just_pressed("DoesNotExist", &keyboard, &mouse, &touches));
        assert!(!actions.just_released("DoesNotExist", &keyboard, &mouse, &touches));
    }
}
