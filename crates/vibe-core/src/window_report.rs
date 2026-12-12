//! What the window reported between two frames (REQ-CORE-013).
//!
//! The window loop sends a [`WindowReport`] for each thing that happened. Systems of the
//! phase `Input` read them: `vibe-input` builds the state of keyboard, mouse and touch.

/// Represents keyboard key codes for common keys.
///
/// The window reports no other key: one that is not in this list gives no [`WindowReport`].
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

impl KeyCode {
    /// The key that a key code of the window library stands for, or `None` for a key that the
    /// engine has no mapping for. Such a key is not reported (REQ-INPUT-001).
    pub(crate) fn from_window(key: winit::keyboard::KeyCode) -> Option<Self> {
        letter_or_digit(key).or_else(|| other_key(key))
    }
}

/// The letter or digit that a key code of the window library stands for.
fn letter_or_digit(key: winit::keyboard::KeyCode) -> Option<KeyCode> {
    let key = match key {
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
        _ => return None,
    };
    Some(key)
}

/// The arrow, special, modifier or function key that a key code of the window library
/// stands for.
fn other_key(key: winit::keyboard::KeyCode) -> Option<KeyCode> {
    let key = match key {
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
        _ => return None,
    };
    Some(key)
}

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
    fn test_winit_conversion() {
        use winit::keyboard::KeyCode as Key;

        let pairs = [
            (Key::KeyA, KeyCode::A),
            (Key::KeyZ, KeyCode::Z),
            (Key::Digit0, KeyCode::Digit0),
            (Key::Digit9, KeyCode::Digit9),
            (Key::ArrowUp, KeyCode::ArrowUp),
            (Key::ArrowDown, KeyCode::ArrowDown),
            (Key::Space, KeyCode::Space),
            (Key::Enter, KeyCode::Enter),
            (Key::Escape, KeyCode::Escape),
            (Key::ShiftLeft, KeyCode::ShiftLeft),
            (Key::ControlLeft, KeyCode::ControlLeft),
            (Key::AltLeft, KeyCode::AltLeft),
            (Key::F1, KeyCode::F1),
            (Key::F12, KeyCode::F12),
        ];
        for (key, expected) in pairs {
            assert_eq!(KeyCode::from_window(key), Some(expected), "{key:?}");
        }
    }

    /// Every key code of the window library that the engine has no mapping for.
    #[rustfmt::skip]
    const WITHOUT_MAPPING: &[winit::keyboard::KeyCode] = {
        use winit::keyboard::KeyCode as Key;
        &[
            Key::Backquote, Key::Backslash, Key::BracketLeft, Key::BracketRight, Key::Comma,
            Key::Equal, Key::IntlBackslash, Key::IntlRo, Key::IntlYen, Key::Minus, Key::Period,
            Key::Quote, Key::Semicolon, Key::Slash, Key::CapsLock, Key::ContextMenu,
            Key::SuperLeft, Key::SuperRight, Key::Convert, Key::KanaMode, Key::Lang1,
            Key::Lang2, Key::Lang3, Key::Lang4, Key::Lang5, Key::NonConvert, Key::Delete,
            Key::End, Key::Help, Key::Home, Key::Insert, Key::PageDown, Key::PageUp,
            Key::NumLock, Key::Numpad0, Key::Numpad1, Key::Numpad2, Key::Numpad3, Key::Numpad4,
            Key::Numpad5, Key::Numpad6, Key::Numpad7, Key::Numpad8, Key::Numpad9,
            Key::NumpadAdd, Key::NumpadBackspace, Key::NumpadClear, Key::NumpadClearEntry,
            Key::NumpadComma, Key::NumpadDecimal, Key::NumpadDivide, Key::NumpadEnter,
            Key::NumpadEqual, Key::NumpadHash, Key::NumpadMemoryAdd, Key::NumpadMemoryClear,
            Key::NumpadMemoryRecall, Key::NumpadMemoryStore, Key::NumpadMemorySubtract,
            Key::NumpadMultiply, Key::NumpadParenLeft, Key::NumpadParenRight, Key::NumpadStar,
            Key::NumpadSubtract, Key::Fn, Key::FnLock, Key::PrintScreen, Key::ScrollLock,
            Key::Pause, Key::BrowserBack, Key::BrowserFavorites, Key::BrowserForward,
            Key::BrowserHome, Key::BrowserRefresh, Key::BrowserSearch, Key::BrowserStop,
            Key::Eject, Key::LaunchApp1, Key::LaunchApp2, Key::LaunchMail, Key::MediaPlayPause,
            Key::MediaSelect, Key::MediaStop, Key::MediaTrackNext, Key::MediaTrackPrevious,
            Key::Power, Key::Sleep, Key::AudioVolumeDown, Key::AudioVolumeMute,
            Key::AudioVolumeUp, Key::WakeUp, Key::Meta, Key::Hyper, Key::Turbo, Key::Abort,
            Key::Resume, Key::Suspend, Key::Again, Key::Copy, Key::Cut, Key::Find, Key::Open,
            Key::Paste, Key::Props, Key::Select, Key::Undo, Key::Hiragana, Key::Katakana,
            Key::F13, Key::F14, Key::F15, Key::F16, Key::F17, Key::F18, Key::F19, Key::F20,
            Key::F21, Key::F22, Key::F23, Key::F24, Key::F25, Key::F26, Key::F27, Key::F28,
            Key::F29, Key::F30, Key::F31, Key::F32, Key::F33, Key::F34, Key::F35,
        ]
    };

    #[test]
    fn req_input_001_a_key_without_a_mapping_converts_to_nothing() {
        for &key in WITHOUT_MAPPING {
            assert_eq!(KeyCode::from_window(key), None, "{key:?}");
        }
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
