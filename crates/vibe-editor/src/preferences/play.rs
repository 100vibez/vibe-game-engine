//! How Play shows the game: in the Viewport or in a window of its own, and the keys that take
//! the input back from a game in the Viewport (REQ-EDITOR-250, REQ-EDITOR-252); whether
//! the game is built in the background (REQ-EDITOR-260); and whether Stop keeps the edits
//! made during Play (REQ-EDITOR-262).

use serde::{Deserialize, Serialize};

/// The keys that take the input back from the game when the preferences name none, or keys
/// that cannot be read.
pub const DEFAULT_RELEASE_KEYS: &str = "Shift+F1";

/// How Play shows the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayPreferences {
    /// Play shows the game in a window of its own, as before ADR-0076, and not in the
    /// Viewport: for a game that needs its own window, such as one in full screen.
    pub in_window: bool,
    /// The keys that give the pointer and the keys back to the editor while a game in the
    /// Viewport has them, written as the menus write them: modifiers and a key joined by `+`,
    /// such as `Shift+F1` or `Ctrl+Alt+G`.
    pub release_keys: String,
    /// Play camera keys, using the same syntax as the release keys.
    pub camera_keys: String,
    /// The editor builds the game in the background a second after its sources change, so
    /// that Play finds it built (REQ-EDITOR-260).
    pub build_in_background: bool,
    /// Stop keeps the changes of the scene made while the game played in the Viewport; off,
    /// Stop puts the scene back as it was before Play (REQ-EDITOR-262).
    pub keep_edits: bool,
}

impl Default for PlayPreferences {
    fn default() -> Self {
        Self {
            in_window: false,
            release_keys: DEFAULT_RELEASE_KEYS.to_owned(),
            camera_keys: "Shift+F2".into(),
            build_in_background: true,
            keep_edits: true,
        }
    }
}

impl PlayPreferences {
    /// Play camera keys. The release shortcut always takes precedence.
    pub(crate) fn camera_shortcut(&self) -> egui::KeyboardShortcut {
        let release = self.release_shortcut();
        parse_shortcut(&self.camera_keys)
            .filter(|keys| *keys != release)
            .unwrap_or_else(|| {
                let key = if release.logical_key == egui::Key::F2 {
                    egui::Key::F1
                } else {
                    egui::Key::F2
                };
                egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, key)
            })
    }

    pub(super) fn check_camera_keys(&mut self) {
        let keys = self.camera_shortcut();
        if parse_shortcut(&self.camera_keys) != Some(keys) {
            let fallback = keys.format(&egui::ModifierNames::NAMES, false);
            log::warn!("Play camera keys must be readable and different from release keys. Keeping {fallback}.");
            self.camera_keys = fallback;
        }
    }

    /// The keys that take the input back from the game. Keys that cannot be read are
    /// [`DEFAULT_RELEASE_KEYS`], with a warning in the log.
    #[must_use]
    pub fn release_shortcut(&self) -> egui::KeyboardShortcut {
        parse_shortcut(&self.release_keys).unwrap_or_else(|| {
            log::warn!(
                "The release keys {:?} of the preferences cannot be read; {DEFAULT_RELEASE_KEYS} \
                 takes the input back from the game",
                self.release_keys
            );
            default_shortcut()
        })
    }
}

/// Shift+F1.
fn default_shortcut() -> egui::KeyboardShortcut {
    egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::F1)
}

/// Reads keys such as `Shift+F1`: modifiers, then one key, joined by `+`. A modifier is
/// `Shift`, `Ctrl`, `Alt` (or `Option`), or `Cmd` (`Command`, for the Command key of a Mac).
fn parse_shortcut(text: &str) -> Option<egui::KeyboardShortcut> {
    let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let key = egui::Key::from_name(parts.pop()?)?;
    let mut modifiers = egui::Modifiers::NONE;
    for part in parts {
        let modifier = match part.to_ascii_lowercase().as_str() {
            "shift" => egui::Modifiers::SHIFT,
            "ctrl" | "control" => egui::Modifiers::CTRL,
            "alt" | "option" => egui::Modifiers::ALT,
            "cmd" | "command" => egui::Modifiers::MAC_CMD,
            _ => return None,
        };
        modifiers |= modifier;
    }
    Some(egui::KeyboardShortcut::new(modifiers, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_252_the_release_keys_are_shift_f1_by_default() {
        let preferences = PlayPreferences::default();
        assert_eq!(preferences.release_shortcut(), default_shortcut());
        assert!(
            !preferences.in_window,
            "Play shows the game in the Viewport"
        );
    }

    #[test]
    fn req_editor_252_other_release_keys_are_read_from_the_preferences() {
        let keys = |text: &str| PlayPreferences {
            release_keys: text.to_owned(),
            ..PlayPreferences::default()
        };
        let ctrl_alt_g =
            egui::KeyboardShortcut::new(egui::Modifiers::CTRL | egui::Modifiers::ALT, egui::Key::G);
        assert_eq!(keys("Ctrl+Alt+G").release_shortcut(), ctrl_alt_g);
        assert_eq!(keys(" shift + F1 ").release_shortcut(), default_shortcut());
        let escape = egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::Escape);
        assert_eq!(keys("Escape").release_shortcut(), escape);
        for unreadable in ["", "Shift+", "Hyper+F1", "Shift+NotAKey"] {
            let read = keys(unreadable).release_shortcut();
            assert_eq!(read, default_shortcut(), "{unreadable:?}");
        }
    }

    #[test]
    fn req_editor_250_preferences_without_the_section_play_in_the_viewport() {
        let read: PlayPreferences = serde_json::from_str("{}").expect("read");
        assert_eq!(read, PlayPreferences::default());
        let read: PlayPreferences = serde_json::from_str(r#"{"in_window":true}"#).expect("read");
        assert!(read.in_window);
        assert_eq!(read.release_keys, DEFAULT_RELEASE_KEYS);
    }

    #[test]
    fn req_editor_262_stop_keeps_the_edits_by_default() {
        assert!(PlayPreferences::default().keep_edits);
        let read: PlayPreferences = serde_json::from_str("{}").expect("read");
        assert!(read.keep_edits, "preferences of before keep the edits");
        let off = r#"{"keep_edits":false}"#;
        let read: PlayPreferences = serde_json::from_str(off).expect("read");
        assert!(!read.keep_edits);
    }

    #[test]
    fn req_editor_260_the_game_is_built_in_the_background_by_default() {
        assert!(PlayPreferences::default().build_in_background);
        let read: PlayPreferences = serde_json::from_str("{}").expect("read");
        assert!(read.build_in_background, "preferences of before keep it on");
        let off = r#"{"build_in_background":false}"#;
        let read: PlayPreferences = serde_json::from_str(off).expect("read");
        assert!(!read.build_in_background);
    }

    #[test]
    fn req_editor_295_play_camera_keys_cannot_take_the_release_keys() {
        let mut play = PlayPreferences::default();
        let before = play.camera_shortcut();
        play.camera_keys.clone_from(&play.release_keys);
        play.check_camera_keys();
        assert_eq!(play.camera_shortcut(), before);
        assert_eq!(play.camera_keys, "Shift+F2");
        play.camera_keys = "F6".into();
        play.check_camera_keys();
        assert_eq!(play.camera_shortcut().logical_key, egui::Key::F6);
    }
}
