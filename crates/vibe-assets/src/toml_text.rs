//! Reading a file of the engine written in TOML into a type of another crate, with the line
//! of the first error.
//!
//! The kinds of file of the engine that a person writes (ADR-0017) are TOML. A crate whose
//! type describes such a file derives `serde::Deserialize` for it and reads it here, so that
//! one parser serves them all.

use std::fmt;

use serde::de::DeserializeOwned;

/// Why the text of a file in TOML is not a value of its type: a syntax error, a field that
/// the type does not have, or a value of the wrong kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TomlError {
    line: usize,
    message: String,
}

impl TomlError {
    /// The line of the file, counted from 1.
    #[must_use]
    pub fn line(&self) -> usize {
        self.line
    }
}

impl fmt::Display for TomlError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for TomlError {}

/// The value of type `T` that `text`, the content of a file in TOML, describes.
///
/// # Errors
///
/// A [`TomlError`] with the line and the reason when `text` is not TOML or does not describe
/// a `T`.
///
/// ```
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// #[serde(deny_unknown_fields)]
/// struct Door {
///     width: f32,
/// }
///
/// let door: Door = vibe_assets::read_toml("width = 0.9\n").expect("a door");
/// assert_eq!(door.width, 0.9);
/// let error = vibe_assets::read_toml::<Door>("width = 0.9\nheight = 2\n").err();
/// assert_eq!(error.map(|e| e.line()), Some(2));
/// ```
pub fn read_toml<T: DeserializeOwned>(text: &str) -> Result<T, TomlError> {
    toml::from_str(text).map_err(|error| {
        let at = error.span().map_or(0, |span| span.start);
        TomlError {
            line: 1 + text
                .as_bytes()
                .iter()
                .take(at)
                .filter(|byte| **byte == b'\n')
                .count(),
            message: error.message().trim().replace('\n', ", "),
        }
    })
}
