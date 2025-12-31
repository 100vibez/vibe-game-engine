//! Window and input event handling helpers.
//!
//! This module contains helper functions for event handling operations.
//! The main event handling logic remains in `ApplicationHandler::window_event()`
//! but uses these helpers for specific tasks.

/// Converts winit key codes to vibe-ui key codes.
pub fn convert_key_code(code: winit::keyboard::KeyCode) -> vibe_ui::event::KeyCode {
    use vibe_ui::event::KeyCode;
    use winit::keyboard::KeyCode as WK;

    match code {
        WK::KeyA => KeyCode::A,
        WK::KeyB => KeyCode::B,
        WK::KeyC => KeyCode::C,
        WK::KeyD => KeyCode::D,
        WK::KeyE => KeyCode::E,
        WK::KeyF => KeyCode::F,
        WK::KeyG => KeyCode::G,
        WK::KeyH => KeyCode::H,
        WK::KeyI => KeyCode::I,
        WK::KeyJ => KeyCode::J,
        WK::KeyK => KeyCode::K,
        WK::KeyL => KeyCode::L,
        WK::KeyM => KeyCode::M,
        WK::KeyN => KeyCode::N,
        WK::KeyO => KeyCode::O,
        WK::KeyP => KeyCode::P,
        WK::KeyQ => KeyCode::Q,
        WK::KeyR => KeyCode::R,
        WK::KeyS => KeyCode::S,
        WK::KeyT => KeyCode::T,
        WK::KeyU => KeyCode::U,
        WK::KeyV => KeyCode::V,
        WK::KeyW => KeyCode::W,
        WK::KeyX => KeyCode::X,
        WK::KeyY => KeyCode::Y,
        WK::KeyZ => KeyCode::Z,
        WK::Digit0 => KeyCode::Key0,
        WK::Digit1 => KeyCode::Key1,
        WK::Digit2 => KeyCode::Key2,
        WK::Digit3 => KeyCode::Key3,
        WK::Digit4 => KeyCode::Key4,
        WK::Digit5 => KeyCode::Key5,
        WK::Digit6 => KeyCode::Key6,
        WK::Digit7 => KeyCode::Key7,
        WK::Digit8 => KeyCode::Key8,
        WK::Digit9 => KeyCode::Key9,
        WK::ArrowUp => KeyCode::Up,
        WK::ArrowDown => KeyCode::Down,
        WK::ArrowLeft => KeyCode::Left,
        WK::ArrowRight => KeyCode::Right,
        WK::Escape => KeyCode::Escape,
        WK::Enter => KeyCode::Enter,
        WK::Tab => KeyCode::Tab,
        WK::Space => KeyCode::Space,
        WK::Backspace => KeyCode::Backspace,
        WK::Delete => KeyCode::Delete,
        _ => KeyCode::Unknown,
    }
}
