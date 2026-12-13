//! The keys of the keyboard, named by their place (REQ-INPUT-001, REQ-INPUT-008).

use serde::{Deserialize, Serialize};

/// Declares [`KeyCode`] and its conversion from the window library, from one list of pairs:
/// the name of the engine, and the name of the window library.
macro_rules! key_codes {
    ($($name:ident = $window:ident),* $(,)?) => {
        /// A key of the keyboard, named by its place on a US keyboard and not by what is
        /// printed on it: `KeyCode::W` is the key at the place of W, whatever the layout.
        ///
        /// There is one for each key code of the window library, with the same name, except
        /// that the letters are `A` to `Z` and not `KeyA` to `KeyZ` (REQ-INPUT-008). In a file
        /// of bindings a key is written by its name, such as `"Space"` or `"NumpadAdd"`.
        #[allow(missing_docs)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum KeyCode {
            $($name,)*
        }

        impl KeyCode {
            /// Every key, in the order of the window library.
            pub const ALL: &'static [KeyCode] = &[$(KeyCode::$name,)*];

            /// The key that a key code of the window library stands for. `None` only for a
            /// key code that a later version of the window library adds; such a key is not
            /// reported (REQ-INPUT-001).
            pub(crate) fn from_window(key: winit::keyboard::KeyCode) -> Option<Self> {
                match key {
                    $(winit::keyboard::KeyCode::$window => Some(KeyCode::$name),)*
                    _ => None,
                }
            }
        }

        /// Every key code of the window library, in the order of [`KeyCode::ALL`].
        #[cfg(test)]
        const WINDOW_KEYS: &[winit::keyboard::KeyCode] = &[$(winit::keyboard::KeyCode::$window,)*];
    };
}

key_codes! {
    // The keys that write characters.
    Backquote = Backquote, Backslash = Backslash, BracketLeft = BracketLeft,
    BracketRight = BracketRight, Comma = Comma,
    Digit0 = Digit0, Digit1 = Digit1, Digit2 = Digit2, Digit3 = Digit3, Digit4 = Digit4,
    Digit5 = Digit5, Digit6 = Digit6, Digit7 = Digit7, Digit8 = Digit8, Digit9 = Digit9,
    Equal = Equal, IntlBackslash = IntlBackslash, IntlRo = IntlRo, IntlYen = IntlYen,
    A = KeyA, B = KeyB, C = KeyC, D = KeyD, E = KeyE, F = KeyF, G = KeyG, H = KeyH, I = KeyI,
    J = KeyJ, K = KeyK, L = KeyL, M = KeyM, N = KeyN, O = KeyO, P = KeyP, Q = KeyQ, R = KeyR,
    S = KeyS, T = KeyT, U = KeyU, V = KeyV, W = KeyW, X = KeyX, Y = KeyY, Z = KeyZ,
    Minus = Minus, Period = Period, Quote = Quote, Semicolon = Semicolon, Slash = Slash,
    // Modifiers and the other keys of the main block.
    AltLeft = AltLeft, AltRight = AltRight, Backspace = Backspace, CapsLock = CapsLock,
    ContextMenu = ContextMenu, ControlLeft = ControlLeft, ControlRight = ControlRight,
    Enter = Enter, SuperLeft = SuperLeft, SuperRight = SuperRight, ShiftLeft = ShiftLeft,
    ShiftRight = ShiftRight, Space = Space, Tab = Tab,
    // Keys of Japanese and Korean keyboards.
    Convert = Convert, KanaMode = KanaMode, Lang1 = Lang1, Lang2 = Lang2, Lang3 = Lang3,
    Lang4 = Lang4, Lang5 = Lang5, NonConvert = NonConvert,
    // Navigation.
    Delete = Delete, End = End, Help = Help, Home = Home, Insert = Insert,
    PageDown = PageDown, PageUp = PageUp,
    ArrowDown = ArrowDown, ArrowLeft = ArrowLeft, ArrowRight = ArrowRight, ArrowUp = ArrowUp,
    // The number pad.
    NumLock = NumLock, Numpad0 = Numpad0, Numpad1 = Numpad1, Numpad2 = Numpad2,
    Numpad3 = Numpad3, Numpad4 = Numpad4, Numpad5 = Numpad5, Numpad6 = Numpad6,
    Numpad7 = Numpad7, Numpad8 = Numpad8, Numpad9 = Numpad9, NumpadAdd = NumpadAdd,
    NumpadBackspace = NumpadBackspace, NumpadClear = NumpadClear,
    NumpadClearEntry = NumpadClearEntry, NumpadComma = NumpadComma,
    NumpadDecimal = NumpadDecimal, NumpadDivide = NumpadDivide, NumpadEnter = NumpadEnter,
    NumpadEqual = NumpadEqual, NumpadHash = NumpadHash, NumpadMemoryAdd = NumpadMemoryAdd,
    NumpadMemoryClear = NumpadMemoryClear, NumpadMemoryRecall = NumpadMemoryRecall,
    NumpadMemoryStore = NumpadMemoryStore, NumpadMemorySubtract = NumpadMemorySubtract,
    NumpadMultiply = NumpadMultiply, NumpadParenLeft = NumpadParenLeft,
    NumpadParenRight = NumpadParenRight, NumpadStar = NumpadStar,
    NumpadSubtract = NumpadSubtract,
    // The function block, and keys of media and of the system.
    Escape = Escape, Fn = Fn, FnLock = FnLock, PrintScreen = PrintScreen,
    ScrollLock = ScrollLock, Pause = Pause, BrowserBack = BrowserBack,
    BrowserFavorites = BrowserFavorites, BrowserForward = BrowserForward,
    BrowserHome = BrowserHome, BrowserRefresh = BrowserRefresh, BrowserSearch = BrowserSearch,
    BrowserStop = BrowserStop, Eject = Eject, LaunchApp1 = LaunchApp1, LaunchApp2 = LaunchApp2,
    LaunchMail = LaunchMail, MediaPlayPause = MediaPlayPause, MediaSelect = MediaSelect,
    MediaStop = MediaStop, MediaTrackNext = MediaTrackNext,
    MediaTrackPrevious = MediaTrackPrevious, Power = Power, Sleep = Sleep,
    AudioVolumeDown = AudioVolumeDown, AudioVolumeMute = AudioVolumeMute,
    AudioVolumeUp = AudioVolumeUp, WakeUp = WakeUp, Meta = Meta, Hyper = Hyper, Turbo = Turbo,
    Abort = Abort, Resume = Resume, Suspend = Suspend, Again = Again, Copy = Copy, Cut = Cut,
    Find = Find, Open = Open, Paste = Paste, Props = Props, Select = Select, Undo = Undo,
    Hiragana = Hiragana, Katakana = Katakana,
    // Function keys.
    F1 = F1, F2 = F2, F3 = F3, F4 = F4, F5 = F5, F6 = F6, F7 = F7, F8 = F8, F9 = F9,
    F10 = F10, F11 = F11, F12 = F12, F13 = F13, F14 = F14, F15 = F15, F16 = F16, F17 = F17,
    F18 = F18, F19 = F19, F20 = F20, F21 = F21, F22 = F22, F23 = F23, F24 = F24, F25 = F25,
    F26 = F26, F27 = F27, F28 = F28, F29 = F29, F30 = F30, F31 = F31, F32 = F32, F33 = F33,
    F34 = F34, F35 = F35,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use winit::keyboard::KeyCode as Key;

    /// The number of key codes of the window library, version 0.30: the variants of its
    /// `KeyCode`.
    const KEYS_OF_THE_WINDOW_LIBRARY: usize = 194;

    #[test]
    fn req_input_008_every_key_code_of_the_window_library_has_a_key_of_its_own() {
        assert_eq!(WINDOW_KEYS.len(), KEYS_OF_THE_WINDOW_LIBRARY);
        let distinct: HashSet<_> = WINDOW_KEYS.iter().collect();
        assert_eq!(distinct.len(), WINDOW_KEYS.len());

        let mut keys = HashSet::new();
        for (&window_key, &key) in WINDOW_KEYS.iter().zip(KeyCode::ALL) {
            assert_eq!(
                KeyCode::from_window(window_key),
                Some(key),
                "{window_key:?}"
            );
            assert!(keys.insert(key), "{key:?} twice");
        }
        assert_eq!(keys.len(), KEYS_OF_THE_WINDOW_LIBRARY);
    }

    /// The groups that a game needs most, by name: what was not reported before #564.
    #[test]
    fn req_input_008_punctuation_navigation_number_pad_and_modifiers_are_keys() {
        let pairs = [
            (Key::KeyA, KeyCode::A),
            (Key::KeyZ, KeyCode::Z),
            (Key::Digit0, KeyCode::Digit0),
            (Key::F12, KeyCode::F12),
            (Key::F24, KeyCode::F24),
            (Key::Minus, KeyCode::Minus),
            (Key::BracketLeft, KeyCode::BracketLeft),
            (Key::Semicolon, KeyCode::Semicolon),
            (Key::Backquote, KeyCode::Backquote),
            (Key::Home, KeyCode::Home),
            (Key::PageDown, KeyCode::PageDown),
            (Key::Delete, KeyCode::Delete),
            (Key::Numpad0, KeyCode::Numpad0),
            (Key::NumpadEnter, KeyCode::NumpadEnter),
            (Key::NumpadAdd, KeyCode::NumpadAdd),
            (Key::CapsLock, KeyCode::CapsLock),
            (Key::SuperLeft, KeyCode::SuperLeft),
            (Key::ControlRight, KeyCode::ControlRight),
            (Key::Escape, KeyCode::Escape),
        ];
        for (window_key, key) in pairs {
            assert_eq!(
                KeyCode::from_window(window_key),
                Some(key),
                "{window_key:?}"
            );
        }
    }

    /// REQ-INPUT-001, criterion 1: no key code but Escape gives Escape.
    #[test]
    fn req_input_001_only_escape_converts_to_escape() {
        for &window_key in WINDOW_KEYS {
            let escape = KeyCode::from_window(window_key) == Some(KeyCode::Escape);
            assert_eq!(escape, window_key == Key::Escape, "{window_key:?}");
        }
    }
}
