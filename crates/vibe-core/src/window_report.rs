//! What the window reported between two frames (REQ-CORE-013).
//!
//! The window loop sends a [`WindowReport`] for each thing that happened. Systems of the
//! phase `Input` read them: `vibe-input` builds the state of keyboard, mouse and touch.

use crate::KeyCode;
use serde::{Deserialize, Serialize};

/// Represents mouse buttons. In a file of bindings a button is written as `"Left"`,
/// `"Right"`, `"Middle"` or `{"Other": 5}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

/// Represents the phase of a touch event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchPhase {
    /// Touch began - finger touched the screen
    Started,
    /// Touch moved - finger moved across the screen
    Moved,
    /// Touch ended - finger lifted from the screen
    Ended,
    /// Touch was cancelled by the system
    Cancelled,
}

/// Conversion from the touch phase of the window library.
impl From<winit::event::TouchPhase> for TouchPhase {
    fn from(phase: winit::event::TouchPhase) -> Self {
        match phase {
            winit::event::TouchPhase::Started => TouchPhase::Started,
            winit::event::TouchPhase::Moved => TouchPhase::Moved,
            winit::event::TouchPhase::Ended => TouchPhase::Ended,
            winit::event::TouchPhase::Cancelled => TouchPhase::Cancelled,
        }
    }
}

/// One thing that the window reported. It is an event: read it with an `EventReader`.
///
/// A test sends reports by hand, and the next `App::update` shows them to every system as
/// a window would:
///
/// ```
/// use vibe_core::{App, KeyCode, WindowReport};
///
/// let mut app = App::new();
/// app.world_mut()
///     .send_event(WindowReport::Key { key: KeyCode::Space, pressed: true });
/// app.update();
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowReport {
    /// A key went down or up. A key that is held is reported once, not again for each time
    /// that the system repeats it.
    Key {
        /// The key.
        key: KeyCode,
        /// Down when true.
        pressed: bool,
    },
    /// The pointer moved to a place in the window, in pixels.
    PointerMoved {
        /// From the left edge.
        x: f32,
        /// From the top edge.
        y: f32,
    },
    /// The pointer came into the window. Its place follows as [`Self::PointerMoved`].
    PointerEntered,
    /// The pointer went out of the window.
    PointerLeft,
    /// The mouse itself moved, as the device measured it. It says nothing about the place of
    /// the pointer, and it also comes while the pointer is held in place or at the edge of
    /// the screen. The unit is that of the device.
    RawMotion {
        /// To the right.
        x: f32,
        /// Down.
        y: f32,
    },
    /// A mouse button went down or up.
    MouseButton {
        /// The button.
        button: MouseButton,
        /// Down when true.
        pressed: bool,
    },
    /// The wheel turned.
    Scrolled {
        /// To the side.
        x: f32,
        /// Up or down.
        y: f32,
    },
    /// A finger touched, moved or left the screen.
    Touch {
        /// The number of the finger, the same from start to end.
        id: u64,
        /// From the left edge, in pixels.
        x: f32,
        /// From the top edge, in pixels.
        y: f32,
        /// What the finger did.
        phase: TouchPhase,
    },
    /// The window has a new size, in pixels.
    Resized {
        /// The new width.
        width: u32,
        /// The new height.
        height: u32,
    },
    /// The window got or lost the focus.
    Focused(bool),
}
crate::event!(WindowReport);

#[cfg(test)]
mod tests {
    use super::*;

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
    fn test_touch_phase_from_winit() {
        assert_eq!(
            TouchPhase::from(winit::event::TouchPhase::Started),
            TouchPhase::Started
        );
        assert_eq!(
            TouchPhase::from(winit::event::TouchPhase::Moved),
            TouchPhase::Moved
        );
        assert_eq!(
            TouchPhase::from(winit::event::TouchPhase::Ended),
            TouchPhase::Ended
        );
        assert_eq!(
            TouchPhase::from(winit::event::TouchPhase::Cancelled),
            TouchPhase::Cancelled
        );
    }
}
