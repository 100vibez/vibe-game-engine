//! UI event types and handling.

use glam::Vec2;

/// A UI input event.
#[derive(Debug, Clone)]
pub enum UiEvent {
    // Mouse events
    /// Mouse cursor moved.
    MouseMove {
        /// Cursor position in UI coordinates.
        position: Vec2,
    },
    /// Mouse button pressed or released.
    MouseButton {
        /// Which button.
        button: MouseButton,
        /// Pressed or released.
        state: ButtonState,
        /// Cursor position at event time.
        position: Vec2,
        /// Active modifier keys.
        modifiers: Modifiers,
    },
    /// Mouse wheel scrolled.
    MouseWheel {
        /// Scroll delta (positive = up/right).
        delta: Vec2,
        /// Cursor position at event time.
        position: Vec2,
    },

    // Keyboard events
    /// Key pressed.
    KeyDown {
        /// The key that was pressed.
        key: KeyCode,
        /// Active modifier keys.
        modifiers: Modifiers,
    },
    /// Key released.
    KeyUp {
        /// The key that was released.
        key: KeyCode,
        /// Active modifier keys.
        modifiers: Modifiers,
    },
    /// Character input (for text entry).
    CharInput {
        /// The character that was typed.
        char: char,
    },

    // Focus events
    /// Widget gained focus.
    FocusGained,
    /// Widget lost focus.
    FocusLost,

    // Hover events
    /// Mouse cursor entered the widget.
    HoverEnter,
    /// Mouse cursor left the widget.
    HoverLeave,

    // Touch events
    /// Touch started.
    TouchStart {
        /// Unique touch identifier.
        id: u64,
        /// Touch position.
        position: Vec2,
    },
    /// Touch moved.
    TouchMove {
        /// Unique touch identifier.
        id: u64,
        /// Touch position.
        position: Vec2,
    },
    /// Touch ended.
    TouchEnd {
        /// Unique touch identifier.
        id: u64,
        /// Final touch position.
        position: Vec2,
    },
}

/// Mouse button identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    /// Left mouse button (primary).
    Left,
    /// Right mouse button (secondary).
    Right,
    /// Middle mouse button (wheel click).
    Middle,
    /// Additional button.
    Other(u8),
}

/// Button press state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonState {
    /// Button was pressed down.
    Pressed,
    /// Button was released.
    Released,
}

/// Keyboard modifier keys.
#[derive(Debug, Clone, Copy, Default)]
pub struct Modifiers {
    /// Shift key is held.
    pub shift: bool,
    /// Control key is held.
    pub ctrl: bool,
    /// Alt/Option key is held.
    pub alt: bool,
    /// Super/Command/Windows key is held.
    pub logo: bool,
}

impl Modifiers {
    /// Returns `true` if any modifier is held.
    #[must_use]
    pub fn any(&self) -> bool {
        self.shift || self.ctrl || self.alt || self.logo
    }

    /// Returns `true` if no modifiers are held.
    #[must_use]
    pub fn none(&self) -> bool {
        !self.any()
    }
}

/// Response from event handling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventResponse {
    /// Event was not handled, continue propagation.
    Ignored,
    /// Event was handled, stop propagation.
    Handled,
    /// Event was handled, prevent default behavior.
    PreventDefault,
}

impl EventResponse {
    /// Returns `true` if the event was handled.
    #[must_use]
    pub fn is_handled(&self) -> bool {
        matches!(self, Self::Handled | Self::PreventDefault)
    }
}

/// Cursor icon types for mouse cursor display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CursorIcon {
    /// Default arrow cursor.
    #[default]
    Default,
    /// Text selection cursor (I-beam).
    Text,
    /// Pointer/hand cursor for clickable items.
    Pointer,
    /// Horizontal resize cursor (left-right).
    ResizeHorizontal,
    /// Vertical resize cursor (up-down).
    ResizeVertical,
    /// Move/drag cursor (four-way arrow).
    Move,
    /// Crosshair cursor.
    Crosshair,
    /// Not allowed / forbidden cursor.
    NotAllowed,
    /// Grab (open hand) cursor.
    Grab,
    /// Grabbing (closed hand) cursor.
    Grabbing,
}

/// Keyboard key codes.
///
/// This is a simplified subset for common UI operations.
/// Can be extended as needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    // Letters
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

    // Numbers
    Key0,
    Key1,
    Key2,
    Key3,
    Key4,
    Key5,
    Key6,
    Key7,
    Key8,
    Key9,

    // Function keys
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

    // Navigation
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,

    // Editing
    Backspace,
    Delete,
    Insert,
    Enter,
    Tab,
    Escape,
    Space,

    // Modifiers (for completeness)
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    ControlRight,
    AltLeft,
    AltRight,
    SuperLeft,
    SuperRight,

    // Other
    Unknown,
}

impl KeyCode {
    /// Returns `true` if this is a printable character key.
    #[must_use]
    pub fn is_printable(&self) -> bool {
        matches!(
            self,
            KeyCode::A
                | KeyCode::B
                | KeyCode::C
                | KeyCode::D
                | KeyCode::E
                | KeyCode::F
                | KeyCode::G
                | KeyCode::H
                | KeyCode::I
                | KeyCode::J
                | KeyCode::K
                | KeyCode::L
                | KeyCode::M
                | KeyCode::N
                | KeyCode::O
                | KeyCode::P
                | KeyCode::Q
                | KeyCode::R
                | KeyCode::S
                | KeyCode::T
                | KeyCode::U
                | KeyCode::V
                | KeyCode::W
                | KeyCode::X
                | KeyCode::Y
                | KeyCode::Z
                | KeyCode::Key0
                | KeyCode::Key1
                | KeyCode::Key2
                | KeyCode::Key3
                | KeyCode::Key4
                | KeyCode::Key5
                | KeyCode::Key6
                | KeyCode::Key7
                | KeyCode::Key8
                | KeyCode::Key9
                | KeyCode::Space
        )
    }
}
