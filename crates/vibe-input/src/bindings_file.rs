//! Actions read from a file, so that a player can change the bindings (REQ-INPUT-012).
//!
//! The file is JSON, as every text file that a program writes (ADR-0017): a game writes it,
//! and a player or a menu of the game changes it.

use std::collections::BTreeMap;
use std::path::Path;
use std::{fmt, fs, io};

use serde::{Deserialize, Serialize};

use crate::{ActionBindings, InputActions};

/// The contents of a file of bindings, to read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingsFile {
    actions: BTreeMap<String, ActionBindings>,
}

/// The contents of a file of bindings, to write: the actions in the order of their names.
#[derive(Serialize)]
struct BindingsFileOut<'a> {
    actions: BTreeMap<&'a str, &'a ActionBindings>,
}

/// Why a file of bindings was not used.
#[derive(Debug)]
pub enum BindingsError {
    /// There is no file at the path.
    Missing,
    /// The file could not be read or written.
    Io(io::Error),
    /// The text is not that of a file of bindings. The message says where and why.
    Invalid(String),
}

impl fmt::Display for BindingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => write!(f, "there is no such file"),
            Self::Io(error) => write!(f, "{error}"),
            Self::Invalid(message) => write!(f, "not a file of bindings: {message}"),
        }
    }
}

impl std::error::Error for BindingsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Missing | Self::Invalid(_) => None,
        }
    }
}

impl InputActions {
    /// Reads actions from the text of a file of bindings:
    ///
    /// ```
    /// use vibe_input::{InputActions, KeyCode};
    ///
    /// let text = r#"{
    ///   "actions": {
    ///     "Jump": [{ "key": "Space" }, "touch"],
    ///     "Look": [{ "mouse_motion": { "sensitivity": 0.002 } }],
    ///     "Move": [{ "vector": { "up": "W", "down": "S", "left": "A", "right": "D" } }],
    ///     "Turn": [{ "axis": { "negative": "Q", "positive": "E" } }],
    ///     "Use": [{ "key": "F" }, { "mouse_button": "Left" }]
    ///   }
    /// }"#;
    /// let actions = InputActions::from_json(text).expect("a file of bindings");
    /// assert!(actions.get_bindings("Move").is_some());
    /// ```
    pub fn from_json(text: &str) -> Result<Self, BindingsError> {
        let file: BindingsFile = serde_json::from_str(text)
            .map_err(|error| BindingsError::Invalid(error.to_string()))?;
        Ok(Self {
            actions: file.actions.into_iter().collect(),
        })
    }

    /// The text of a file of bindings with every action: JSON with indentation, the actions in
    /// the order of their names, and their bindings in the order in which they were added. The
    /// same actions give the same text.
    #[must_use]
    pub fn to_json(&self) -> String {
        let file = BindingsFileOut {
            actions: self
                .actions
                .iter()
                .map(|(name, bindings)| (name.as_str(), bindings))
                .collect(),
        };
        let mut text = serde_json::to_string_pretty(&file)
            .expect("names, keys, buttons and numbers can always be written as JSON");
        text.push('\n');
        text
    }

    /// Takes the bindings of a file over the ones that the game set: each action that the file
    /// names gets the bindings of the file, and every other action stays as it is.
    ///
    /// When the file is missing, cannot be read or is not a file of bindings, nothing changes,
    /// the reason is written to the log, and returned. A missing file is expected, before the
    /// player changed anything, so it is logged as information; the others as warnings.
    pub fn apply_file(&mut self, path: impl AsRef<Path>) -> Result<(), BindingsError> {
        let path = path.as_ref();
        let read = read_file(path);
        match &read {
            Ok(_) => log::info!("Bindings read from {}", path.display()),
            Err(BindingsError::Missing) => {
                log::info!("No bindings at {}; the game's stay", path.display());
            }
            Err(error) => {
                log::warn!("Bindings at {} not used, {error}", path.display());
            }
        }
        self.actions.extend(read?.actions);
        Ok(())
    }

    /// Writes every action into a file of bindings, in the form of [`Self::to_json`].
    pub fn write_file(&self, path: impl AsRef<Path>) -> Result<(), BindingsError> {
        fs::write(path, self.to_json()).map_err(BindingsError::Io)
    }
}

/// Reads the actions of a file of bindings.
fn read_file(path: &Path) -> Result<InputActions, BindingsError> {
    let text = fs::read_to_string(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => BindingsError::Missing,
        _ => BindingsError::Io(error),
    })?;
    InputActions::from_json(&text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InputBinding, KeyCode, MouseButton};

    fn game_defaults() -> InputActions {
        let mut actions = InputActions::new();
        actions.add_action(
            "Move",
            ActionBindings::new().with_vector(KeyCode::W, KeyCode::S, KeyCode::A, KeyCode::D),
        );
        actions.add_action(
            "Turn",
            ActionBindings::new().with_axis(KeyCode::Q, KeyCode::E),
        );
        actions.add_action("Look", ActionBindings::new().with_mouse_motion(0.002));
        actions.add_action(
            "Use",
            ActionBindings::new()
                .with_key(KeyCode::F)
                .with_mouse_button(MouseButton::Other(4))
                .with_touch(),
        );
        actions
    }

    #[test]
    fn req_input_012_actions_written_and_read_again_are_the_same() {
        let actions = game_defaults();
        let text = actions.to_json();
        assert_eq!(InputActions::from_json(&text).expect("read"), actions);
        assert_eq!(game_defaults().to_json(), text, "the same text each time");
    }

    #[test]
    fn req_input_012_the_file_names_actions_keys_and_buttons_by_name() {
        let mut actions = InputActions::new();
        actions.add_action(
            "Use",
            ActionBindings::new()
                .with_key(KeyCode::NumpadAdd)
                .with_mouse_button(MouseButton::Left)
                .with_touch(),
        );
        actions.add_action("Aim", ActionBindings::new().with_mouse_motion(0.5));
        let expected = r#"{
  "actions": {
    "Aim": [
      {
        "mouse_motion": {
          "sensitivity": 0.5,
          "invert_y": false
        }
      }
    ],
    "Use": [
      {
        "key": "NumpadAdd"
      },
      {
        "mouse_button": "Left"
      },
      "touch"
    ]
  }
}
"#;
        assert_eq!(actions.to_json(), expected);
    }

    #[test]
    fn req_input_012_a_text_that_is_not_a_file_of_bindings_is_refused() {
        let bad = [
            "",
            "{",
            r#"{"actions": {"Jump": [{"key": "NoSuchKey"}]}}"#,
            r#"{"actions": {"Jump": [{"key": "KeyW"}]}}"#,
            r#"{"actions": {"Jump": [{"button": "Space"}]}}"#,
            r#"{"actions": {"Move": [{"axis": {"negative": "A"}}]}}"#,
            r#"{"actions": {"Look": [{"mouse_motion": {"sensitivty": 1.0}}]}}"#,
            r#"{"actions": {"Jump": {"key": "Space"}}}"#,
            r#"{"actions": {}, "version": 2}"#,
            r#"{"bindings": {}}"#,
        ];
        for text in bad {
            let error = InputActions::from_json(text).expect_err(text);
            assert!(
                matches!(error, BindingsError::Invalid(_)),
                "{text}: {error}"
            );
            assert!(error.to_string().starts_with("not a file of bindings: "));
        }
    }

    #[test]
    fn req_input_012_a_mouse_motion_without_invert_y_is_not_inverted() {
        let text = r#"{"actions": {"Look": [{"mouse_motion": {"sensitivity": 0.25}}]}}"#;
        let actions = InputActions::from_json(text).expect("read");
        let look = actions.get_bindings("Look").expect("Look");
        assert_eq!(
            look.bindings(),
            [InputBinding::MouseMotion {
                sensitivity: 0.25,
                invert_y: false
            }]
        );
    }
}
