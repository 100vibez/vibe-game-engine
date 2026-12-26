//! The written form of a name with an identity (ADR-0189).

use std::fmt;

use crate::AssetGuid;

use super::IdentityError;

const START: &str = "asset://guid/";
const HINT: &str = "path=";

/// A name that names an asset by its identity: `asset://guid/<GUID>?path=<path>`.
///
/// The GUID is the reference. The path says to a person which asset is meant. It is the path that
/// the asset had when the name was written, can be left out, and is never used to find the asset.
/// In it `%`, `#`, `?`, `&`, spaces and control characters are written as `%` and two digits of
/// base 16 for each byte. Every other character, also of other alphabets, stands for itself.
///
/// What follows a `#` is kept for a part of an asset, such as a node of a model. No part can be
/// named yet, and a name with one is an error.
///
/// ```
/// use vibe_assets::IdentityName;
///
/// let text = "asset://guid/550e8400-e29b-41d4-a716-446655440000?path=models/white%20king.glb";
/// let name = IdentityName::parse(text).expect("a name with an identity").expect("a GUID");
/// assert_eq!(name.hint.as_deref(), Some("models/white king.glb"));
/// assert_eq!(name.to_string(), text);
/// assert!(IdentityName::parse("models/king.glb").is_none(), "a path");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct IdentityName {
    /// The identity: the GUID of the `.vmeta` beside the asset.
    pub guid: AssetGuid,
    /// The path that the asset had when the name was written. Only for a person who reads it.
    pub hint: Option<String>,
}

impl IdentityName {
    /// The name of the asset with an identity, without a hint.
    #[must_use]
    pub fn new(guid: AssetGuid) -> Self {
        Self { guid, hint: None }
    }

    /// The same name with the path that the asset has now, against the asset root, for a
    /// person who reads it.
    #[must_use]
    pub fn with_hint(self, path: impl Into<String>) -> Self {
        Self {
            hint: Some(path.into()),
            ..self
        }
    }

    /// Reads a name. `None` for a name that is not of this form, which is a path.
    ///
    /// # Errors
    ///
    /// [`IdentityError::NotAGuid`] when the name is of this form and has no valid GUID, and
    /// [`IdentityError::NotKnown`] when more than the path follows it.
    pub fn parse(name: &str) -> Option<Result<Self, IdentityError>> {
        let rest = name.trim().strip_prefix(START)?;
        let end = rest.find(['?', '#']).unwrap_or(rest.len());
        let (guid, more) = rest.split_at(end);
        let Ok(guid) = guid.parse::<AssetGuid>() else {
            return Some(Err(IdentityError::NotAGuid(name.to_owned())));
        };
        let hint = match more
            .strip_prefix('?')
            .and_then(|more| more.strip_prefix(HINT))
        {
            Some(path) if !path.contains(['#', '&']) => Some(unescaped(path)),
            None if more.is_empty() => None,
            _ => {
                let (name, more) = (name.to_owned(), more.to_owned());
                return Some(Err(IdentityError::NotKnown(name, more)));
            }
        };
        Some(Ok(Self { guid, hint }))
    }

    /// The same name without its hint.
    #[must_use]
    pub(crate) fn without_hint(self) -> Self {
        Self { hint: None, ..self }
    }
}

impl fmt::Display for IdentityName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{START}{}", self.guid)?;
        let Some(hint) = &self.hint else {
            return Ok(());
        };
        write!(f, "?{HINT}")?;
        for letter in hint.chars() {
            write_escaped(f, letter)?;
        }
        Ok(())
    }
}

fn write_escaped(f: &mut fmt::Formatter<'_>, letter: char) -> fmt::Result {
    let stands_for_itself = !letter.is_control() && !letter.is_whitespace();
    if stands_for_itself && !"%#?&".contains(letter) {
        return write!(f, "{letter}");
    }
    let mut bytes = [0; 4];
    let mut bytes = letter.encode_utf8(&mut bytes).bytes();
    bytes.try_for_each(|byte| write!(f, "%{byte:02X}"))
}

/// The path of a hint. One that is not written right is shown as it is.
fn unescaped(path: &str) -> String {
    urlencoding::decode(path).map_or_else(|_| path.to_owned(), |path| path.into_owned())
}
