//! The engine's keys for the keys of egui, and for its modifiers.

use egui::Key;
use vibe_core::KeyCode;

/// The engine's key at the place of `key`, a physical key as egui names it. `None` for a
/// key that the engine does not have, such as the logical key `Plus`.
pub(super) fn key_code(key: Key) -> Option<KeyCode> {
    Some(match key {
        Key::ArrowDown => KeyCode::ArrowDown,
        Key::ArrowLeft => KeyCode::ArrowLeft,
        Key::ArrowRight => KeyCode::ArrowRight,
        Key::ArrowUp => KeyCode::ArrowUp,
        Key::Escape => KeyCode::Escape,
        Key::Tab => KeyCode::Tab,
        Key::Backspace => KeyCode::Backspace,
        Key::Enter => KeyCode::Enter,
        Key::Space => KeyCode::Space,
        Key::Insert => KeyCode::Insert,
        Key::Delete => KeyCode::Delete,
        Key::Home => KeyCode::Home,
        Key::End => KeyCode::End,
        Key::PageUp => KeyCode::PageUp,
        Key::PageDown => KeyCode::PageDown,
        Key::Comma => KeyCode::Comma,
        Key::Period => KeyCode::Period,
        Key::Semicolon => KeyCode::Semicolon,
        Key::Backslash => KeyCode::Backslash,
        Key::Slash => KeyCode::Slash,
        Key::OpenBracket => KeyCode::BracketLeft,
        Key::CloseBracket => KeyCode::BracketRight,
        Key::Backtick => KeyCode::Backquote,
        Key::Quote => KeyCode::Quote,
        Key::Minus => KeyCode::Minus,
        Key::Equals => KeyCode::Equal,
        Key::Plus => KeyCode::NumpadAdd,
        other => return letter_digit_or_function(other),
    })
}

const LETTERS: [(Key, KeyCode); 26] = [
    (Key::A, KeyCode::A),
    (Key::B, KeyCode::B),
    (Key::C, KeyCode::C),
    (Key::D, KeyCode::D),
    (Key::E, KeyCode::E),
    (Key::F, KeyCode::F),
    (Key::G, KeyCode::G),
    (Key::H, KeyCode::H),
    (Key::I, KeyCode::I),
    (Key::J, KeyCode::J),
    (Key::K, KeyCode::K),
    (Key::L, KeyCode::L),
    (Key::M, KeyCode::M),
    (Key::N, KeyCode::N),
    (Key::O, KeyCode::O),
    (Key::P, KeyCode::P),
    (Key::Q, KeyCode::Q),
    (Key::R, KeyCode::R),
    (Key::S, KeyCode::S),
    (Key::T, KeyCode::T),
    (Key::U, KeyCode::U),
    (Key::V, KeyCode::V),
    (Key::W, KeyCode::W),
    (Key::X, KeyCode::X),
    (Key::Y, KeyCode::Y),
    (Key::Z, KeyCode::Z),
];
const DIGITS: [(Key, KeyCode); 10] = [
    (Key::Num0, KeyCode::Digit0),
    (Key::Num1, KeyCode::Digit1),
    (Key::Num2, KeyCode::Digit2),
    (Key::Num3, KeyCode::Digit3),
    (Key::Num4, KeyCode::Digit4),
    (Key::Num5, KeyCode::Digit5),
    (Key::Num6, KeyCode::Digit6),
    (Key::Num7, KeyCode::Digit7),
    (Key::Num8, KeyCode::Digit8),
    (Key::Num9, KeyCode::Digit9),
];
const FUNCTIONS: [(Key, KeyCode); 12] = [
    (Key::F1, KeyCode::F1),
    (Key::F2, KeyCode::F2),
    (Key::F3, KeyCode::F3),
    (Key::F4, KeyCode::F4),
    (Key::F5, KeyCode::F5),
    (Key::F6, KeyCode::F6),
    (Key::F7, KeyCode::F7),
    (Key::F8, KeyCode::F8),
    (Key::F9, KeyCode::F9),
    (Key::F10, KeyCode::F10),
    (Key::F11, KeyCode::F11),
    (Key::F12, KeyCode::F12),
];

/// The letters, the digits and the function keys.
fn letter_digit_or_function(key: Key) -> Option<KeyCode> {
    let all = LETTERS.iter().chain(&DIGITS).chain(&FUNCTIONS);
    all.into_iter()
        .find(|(egui_key, _)| *egui_key == key)
        .map(|(_, code)| *code)
}

/// The keys of the modifiers that are down in `modifiers`. egui tells modifiers, not which of
/// the two keys of each is down: the left one stands for both.
pub(super) fn modifier_keys(modifiers: egui::Modifiers) -> Vec<KeyCode> {
    let keys = [
        (modifiers.shift, KeyCode::ShiftLeft),
        (modifiers.ctrl, KeyCode::ControlLeft),
        (modifiers.alt, KeyCode::AltLeft),
        (modifiers.mac_cmd, KeyCode::SuperLeft),
    ];
    keys.into_iter()
        .filter_map(|(down, key)| down.then_some(key))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_251_the_keys_of_a_game_have_their_engine_keys() {
        assert_eq!(key_code(Key::W), Some(KeyCode::W));
        assert_eq!(key_code(Key::Num7), Some(KeyCode::Digit7));
        assert_eq!(key_code(Key::F12), Some(KeyCode::F12));
        assert_eq!(key_code(Key::Space), Some(KeyCode::Space));
        assert_eq!(key_code(Key::Escape), Some(KeyCode::Escape));
        assert_eq!(key_code(Key::OpenBracket), Some(KeyCode::BracketLeft));
        assert_eq!(key_code(Key::F20), None);
        let shift_and_cmd = egui::Modifiers::SHIFT | egui::Modifiers::MAC_CMD;
        let expected = [KeyCode::ShiftLeft, KeyCode::SuperLeft];
        assert_eq!(modifier_keys(shift_and_cmd), expected);
    }
}
