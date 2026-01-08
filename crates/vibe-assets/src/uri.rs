//! Asset URI parsing and representation.
//!
//! This module provides the `AssetUri` type for referencing assets by either
//! their stable GUID or their logical path. URIs use the `asset://` scheme.
//!
//! # URI Formats
//!
//! - GUID-based: `asset://guid/{uuid}` - References an asset by its stable GUID
//! - Path-based: `asset://path/{path}` - References an asset by its logical path
//!
//! # Examples
//!
//! ```
//! use vibe_assets::{AssetUri, AssetGuid, AssetPath};
//!
//! // Parse a GUID-based URI
//! let uri = AssetUri::parse("asset://guid/550e8400-e29b-41d4-a716-446655440000").unwrap();
//! assert!(uri.is_guid());
//!
//! // Parse a path-based URI
//! let uri = AssetUri::parse("asset://path/models/hero.glb").unwrap();
//! assert!(uri.is_path());
//! ```

use crate::{AssetGuid, AssetPath};
use std::fmt;
use std::str::FromStr;
use thiserror::Error;

/// The URI scheme for asset references.
pub const ASSET_URI_SCHEME: &str = "asset://";

/// Errors that can occur when parsing an asset URI.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum UriError {
    /// The URI does not start with the expected `asset://` scheme.
    #[error("Invalid URI scheme: expected 'asset://'")]
    InvalidScheme,

    /// The GUID portion of the URI is not a valid UUID.
    #[error("Invalid GUID in URI: {0}")]
    InvalidGuid(String),

    /// The URI path is empty.
    #[error("Empty URI path")]
    EmptyPath,

    /// The URI type prefix is not recognized.
    #[error("Invalid URI type: expected 'guid/' or 'path/'")]
    InvalidType,
}

/// A reference to an asset by either GUID or path.
///
/// Asset URIs provide a unified way to reference assets regardless of whether
/// they are identified by their stable GUID or their logical path.
///
/// # Examples
///
/// ```
/// use vibe_assets::{AssetUri, AssetGuid, AssetPath};
///
/// // Create from GUID
/// let guid = AssetGuid::from_bytes([1u8; 16]);
/// let uri = AssetUri::from_guid(guid);
/// assert!(uri.is_guid());
///
/// // Create from path
/// let uri = AssetUri::from_path(AssetPath::new("models/hero.glb"));
/// assert!(uri.is_path());
///
/// // Parse from string
/// let uri: AssetUri = "asset://path/textures/brick.png".parse().unwrap();
/// assert!(uri.is_path());
///
/// // Convert to string and back
/// let s = uri.to_string();
/// let parsed: AssetUri = s.parse().unwrap();
/// assert_eq!(uri, parsed);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AssetUri {
    /// References an asset by its globally unique identifier.
    Guid(AssetGuid),

    /// References an asset by its logical path.
    Path(AssetPath),
}

impl AssetUri {
    /// Parses a string into an asset URI.
    ///
    /// # Arguments
    ///
    /// * `s` - A string in the format `asset://guid/{uuid}` or `asset://path/{path}`
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - The string doesn't start with `asset://`
    /// - The type prefix is not `guid/` or `path/`
    /// - A GUID URI contains an invalid UUID
    /// - A path URI has an empty path
    ///
    /// # Examples
    ///
    /// ```
    /// use vibe_assets::AssetUri;
    ///
    /// let guid_uri = AssetUri::parse("asset://guid/550e8400-e29b-41d4-a716-446655440000");
    /// assert!(guid_uri.is_ok());
    ///
    /// let path_uri = AssetUri::parse("asset://path/textures/brick.png");
    /// assert!(path_uri.is_ok());
    ///
    /// let invalid = AssetUri::parse("file://something");
    /// assert!(invalid.is_err());
    /// ```
    pub fn parse(s: &str) -> Result<Self, UriError> {
        // Check scheme
        if !s.starts_with(ASSET_URI_SCHEME) {
            return Err(UriError::InvalidScheme);
        }

        // Get the part after the scheme
        let rest = &s[ASSET_URI_SCHEME.len()..];

        if let Some(guid_str) = rest.strip_prefix("guid/") {
            if guid_str.is_empty() {
                return Err(UriError::InvalidGuid("empty GUID".to_string()));
            }

            let guid = guid_str
                .parse::<AssetGuid>()
                .map_err(|e| UriError::InvalidGuid(e.to_string()))?;

            Ok(AssetUri::Guid(guid))
        } else if let Some(path_str) = rest.strip_prefix("path/") {
            if path_str.is_empty() {
                return Err(UriError::EmptyPath);
            }

            // URL-decode the path
            let decoded = urlencoding::decode(path_str)
                .map_err(|_| UriError::EmptyPath)?
                .into_owned();

            Ok(AssetUri::Path(AssetPath::new(decoded)))
        } else {
            Err(UriError::InvalidType)
        }
    }

    /// Creates a GUID-based URI from an `AssetGuid`.
    #[must_use]
    pub fn from_guid(guid: AssetGuid) -> Self {
        AssetUri::Guid(guid)
    }

    /// Creates a path-based URI from an `AssetPath`.
    #[must_use]
    pub fn from_path(path: AssetPath) -> Self {
        AssetUri::Path(path)
    }

    /// Returns `true` if this URI references an asset by GUID.
    #[must_use]
    pub fn is_guid(&self) -> bool {
        matches!(self, AssetUri::Guid(_))
    }

    /// Returns `true` if this URI references an asset by path.
    #[must_use]
    pub fn is_path(&self) -> bool {
        matches!(self, AssetUri::Path(_))
    }

    /// Returns the GUID if this is a GUID-based URI.
    #[must_use]
    pub fn as_guid(&self) -> Option<&AssetGuid> {
        match self {
            AssetUri::Guid(guid) => Some(guid),
            AssetUri::Path(_) => None,
        }
    }

    /// Returns the path if this is a path-based URI.
    #[must_use]
    pub fn as_path(&self) -> Option<&AssetPath> {
        match self {
            AssetUri::Guid(_) => None,
            AssetUri::Path(path) => Some(path),
        }
    }
}

impl fmt::Display for AssetUri {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetUri::Guid(guid) => write!(f, "{ASSET_URI_SCHEME}guid/{guid}"),
            AssetUri::Path(path) => {
                let encoded = urlencoding::encode(path.as_str());
                write!(f, "{ASSET_URI_SCHEME}path/{encoded}")
            }
        }
    }
}

impl FromStr for AssetUri {
    type Err = UriError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl From<AssetGuid> for AssetUri {
    fn from(guid: AssetGuid) -> Self {
        AssetUri::Guid(guid)
    }
}

impl From<AssetPath> for AssetUri {
    fn from(path: AssetPath) -> Self {
        AssetUri::Path(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_guid_uri() {
        let uri = AssetUri::parse("asset://guid/550e8400-e29b-41d4-a716-446655440000")
            .expect("should parse valid GUID URI");

        assert!(uri.is_guid());
        assert!(!uri.is_path());
        assert!(uri.as_guid().is_some());
        assert!(uri.as_path().is_none());
    }

    #[test]
    fn test_parse_path_uri() {
        let uri =
            AssetUri::parse("asset://path/models/hero.glb").expect("should parse valid path URI");

        assert!(uri.is_path());
        assert!(!uri.is_guid());
        assert!(uri.as_path().is_some());
        assert!(uri.as_guid().is_none());

        let path = uri.as_path().unwrap();
        assert_eq!(path.as_str(), "models/hero.glb");
    }

    #[test]
    fn test_parse_path_uri_with_spaces() {
        let uri = AssetUri::parse("asset://path/models/my%20hero.glb")
            .expect("should parse URI with encoded spaces");

        let path = uri.as_path().unwrap();
        assert_eq!(path.as_str(), "models/my hero.glb");
    }

    #[test]
    fn test_parse_invalid_scheme() {
        let result = AssetUri::parse("file://path/something");
        assert!(matches!(result, Err(UriError::InvalidScheme)));

        let result = AssetUri::parse("http://path/something");
        assert!(matches!(result, Err(UriError::InvalidScheme)));

        let result = AssetUri::parse("models/hero.glb");
        assert!(matches!(result, Err(UriError::InvalidScheme)));
    }

    #[test]
    fn test_parse_invalid_type() {
        let result = AssetUri::parse("asset://invalid/something");
        assert!(matches!(result, Err(UriError::InvalidType)));

        let result = AssetUri::parse("asset://");
        assert!(matches!(result, Err(UriError::InvalidType)));
    }

    #[test]
    fn test_parse_invalid_guid() {
        let result = AssetUri::parse("asset://guid/not-a-valid-uuid");
        assert!(matches!(result, Err(UriError::InvalidGuid(_))));

        let result = AssetUri::parse("asset://guid/");
        assert!(matches!(result, Err(UriError::InvalidGuid(_))));
    }

    #[test]
    fn test_parse_empty_path() {
        let result = AssetUri::parse("asset://path/");
        assert!(matches!(result, Err(UriError::EmptyPath)));
    }

    #[test]
    fn test_display_guid_uri() {
        let guid: AssetGuid = "550e8400-e29b-41d4-a716-446655440000"
            .parse()
            .expect("should parse GUID");
        let uri = AssetUri::from_guid(guid);

        let display = uri.to_string();
        assert!(display.starts_with("asset://guid/"));
        assert!(display.contains("550e8400-e29b-41d4-a716-446655440000"));
    }

    #[test]
    fn test_display_path_uri() {
        let path = AssetPath::new("models/hero.glb");
        let uri = AssetUri::from_path(path);

        let display = uri.to_string();
        assert_eq!(display, "asset://path/models%2Fhero.glb");
    }

    #[test]
    fn test_roundtrip_guid() {
        let original_guid: AssetGuid = "550e8400-e29b-41d4-a716-446655440000"
            .parse()
            .expect("should parse GUID");
        let uri = AssetUri::from_guid(original_guid);
        let serialized = uri.to_string();
        let parsed: AssetUri = serialized.parse().expect("should parse serialized URI");

        assert_eq!(uri, parsed);
    }

    #[test]
    fn test_roundtrip_path() {
        let original_path = AssetPath::new("textures/brick/diffuse.png");
        let uri = AssetUri::from_path(original_path.clone());
        let serialized = uri.to_string();
        let parsed: AssetUri = serialized.parse().expect("should parse serialized URI");

        match parsed {
            AssetUri::Path(p) => assert_eq!(p.as_str(), original_path.as_str()),
            AssetUri::Guid(_) => panic!("expected Path variant"),
        }
    }

    #[test]
    fn test_from_guid() {
        let guid = AssetGuid::new();
        let uri: AssetUri = guid.into();
        assert!(uri.is_guid());
    }

    #[test]
    fn test_from_path() {
        let path = AssetPath::new("test.glb");
        let uri: AssetUri = path.into();
        assert!(uri.is_path());
    }

    #[test]
    fn test_from_str() {
        let uri: AssetUri = "asset://path/test.glb"
            .parse()
            .expect("should parse from str");
        assert!(uri.is_path());
    }

    #[test]
    fn test_equality() {
        let guid: AssetGuid = "550e8400-e29b-41d4-a716-446655440000"
            .parse()
            .expect("should parse GUID");

        let uri1 = AssetUri::from_guid(guid);
        let uri2 = AssetUri::from_guid(guid);
        let uri3 = AssetUri::from_path(AssetPath::new("test.glb"));

        assert_eq!(uri1, uri2);
        assert_ne!(uri1, uri3);
    }

    #[test]
    fn test_hash() {
        use std::collections::HashSet;

        let guid: AssetGuid = "550e8400-e29b-41d4-a716-446655440000"
            .parse()
            .expect("should parse GUID");
        let uri = AssetUri::from_guid(guid);

        let mut set = HashSet::new();
        set.insert(uri.clone());
        assert!(set.contains(&uri));
    }

    #[test]
    fn test_clone() {
        let uri = AssetUri::from_path(AssetPath::new("test.glb"));
        let cloned = uri.clone();
        assert_eq!(uri, cloned);
    }

    #[test]
    fn test_debug() {
        let uri = AssetUri::from_path(AssetPath::new("test.glb"));
        let debug = format!("{uri:?}");
        assert!(debug.contains("Path"));
    }
}
