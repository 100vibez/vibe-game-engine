//! Persistent asset identifier using 128-bit UUIDs.
//!
//! This module provides [`AssetGuid`], a stable identifier for assets that persists
//! across builds and sessions. Unlike runtime asset IDs, GUIDs are stored in .vmeta
//! files and pack indexes.
//!
//! # Examples
//!
//! ```
//! use vibe_assets::AssetGuid;
//!
//! // Generate a new random GUID
//! let guid = AssetGuid::new();
//! assert!(!guid.is_zero());
//!
//! // Create from raw bytes
//! let guid = AssetGuid::from_bytes([0xAB; 16]);
//!
//! // Parse from string
//! let guid: AssetGuid = "550e8400-e29b-41d4-a716-446655440000".parse().unwrap();
//!
//! // Display as UUID string
//! println!("{}", guid);
//! ```

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;
use uuid::Uuid;

/// Persistent asset identifier (128-bit UUID).
///
/// Unlike `AssetId` which is session-local, `AssetGuid` persists across builds
/// and is used to uniquely identify assets in the asset database and pack files.
///
/// When serialized (JSON, TOML, etc.), it uses the standard UUID string format:
/// `"9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1"`.
///
/// # Examples
///
/// ```
/// use vibe_assets::AssetGuid;
/// use std::collections::HashSet;
///
/// // Create a new random GUID
/// let guid1 = AssetGuid::new();
/// let guid2 = AssetGuid::new();
/// assert_ne!(guid1, guid2);
///
/// // Use as map key
/// let mut set = HashSet::new();
/// set.insert(guid1);
/// assert!(set.contains(&guid1));
///
/// // Serialize/deserialize
/// let json = serde_json::to_string(&guid1).unwrap();
/// let restored: AssetGuid = serde_json::from_str(&json).unwrap();
/// assert_eq!(guid1, restored);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct AssetGuid([u8; 16]);

impl Serialize for AssetGuid {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        // Serialize as a UUID string for human-readable formats (JSON, TOML)
        serializer.serialize_str(&self.to_uuid().to_string())
    }
}

impl<'de> Deserialize<'de> for AssetGuid {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        // Deserialize from a UUID string
        let s = String::deserialize(deserializer)?;
        Uuid::parse_str(&s)
            .map(Self::from_uuid)
            .map_err(serde::de::Error::custom)
    }
}

impl AssetGuid {
    /// A GUID with all bytes set to zero.
    pub const ZERO: Self = Self([0u8; 16]);

    /// Generate a new random GUID using UUID v4.
    #[must_use]
    pub fn new() -> Self {
        Self::from_uuid(Uuid::new_v4())
    }

    /// Create an `AssetGuid` from raw bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// Get the raw bytes of this GUID.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// Convert from a `uuid::Uuid`.
    #[must_use]
    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(*uuid.as_bytes())
    }

    /// Convert to a `uuid::Uuid`.
    #[must_use]
    pub fn to_uuid(&self) -> Uuid {
        Uuid::from_bytes(self.0)
    }

    /// Check if this GUID is the zero GUID.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.0 == [0u8; 16]
    }
}

impl Default for AssetGuid {
    fn default() -> Self {
        Self::ZERO
    }
}

impl Ord for AssetGuid {
    fn cmp(&self, other: &Self) -> Ordering {
        // Lexicographic byte order for deterministic sorting
        self.0.cmp(&other.0)
    }
}

impl PartialOrd for AssetGuid {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for AssetGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_uuid())
    }
}

/// Error type for parsing `AssetGuid` from a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseGuidError {
    message: String,
}

impl fmt::Display for ParseGuidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "failed to parse GUID: {}", self.message)
    }
}

impl std::error::Error for ParseGuidError {}

impl FromStr for AssetGuid {
    type Err = ParseGuidError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(s)
            .map(Self::from_uuid)
            .map_err(|e| ParseGuidError {
                message: e.to_string(),
            })
    }
}

impl From<Uuid> for AssetGuid {
    fn from(uuid: Uuid) -> Self {
        Self::from_uuid(uuid)
    }
}

impl From<AssetGuid> for Uuid {
    fn from(guid: AssetGuid) -> Self {
        guid.to_uuid()
    }
}

impl From<[u8; 16]> for AssetGuid {
    fn from(bytes: [u8; 16]) -> Self {
        Self::from_bytes(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guid_zero() {
        let guid = AssetGuid::ZERO;
        assert!(guid.is_zero());
        assert_eq!(guid.as_bytes(), &[0u8; 16]);
    }

    #[test]
    fn test_guid_default() {
        let guid = AssetGuid::default();
        assert_eq!(guid, AssetGuid::ZERO);
    }

    #[test]
    fn test_guid_new() {
        let guid1 = AssetGuid::new();
        let guid2 = AssetGuid::new();
        assert_ne!(guid1, guid2);
        assert!(!guid1.is_zero());
        assert!(!guid2.is_zero());
    }

    #[test]
    fn test_guid_from_bytes() {
        let bytes = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let guid = AssetGuid::from_bytes(bytes);
        assert_eq!(guid.as_bytes(), &bytes);
    }

    #[test]
    fn test_guid_uuid_roundtrip() {
        let uuid = Uuid::new_v4();
        let guid = AssetGuid::from_uuid(uuid);
        assert_eq!(guid.to_uuid(), uuid);
    }

    #[test]
    fn test_asset_guid_ordering() {
        let a = AssetGuid::from_bytes([0; 16]);
        let b = AssetGuid::from_bytes([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(a < b);
    }

    #[test]
    fn test_guid_ordering_lexicographic() {
        let a = AssetGuid::from_bytes([0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let b = AssetGuid::from_bytes([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(a < b);
    }

    #[test]
    fn test_guid_display_and_parse() {
        let guid = AssetGuid::new();
        let s = guid.to_string();
        let parsed: AssetGuid = s.parse().expect("should parse valid UUID string");
        assert_eq!(guid, parsed);
    }

    #[test]
    fn test_guid_parse_error() {
        let result: Result<AssetGuid, _> = "not-a-valid-uuid".parse();
        assert!(result.is_err());
    }

    #[test]
    fn test_guid_from_conversions() {
        let uuid = Uuid::new_v4();
        let guid: AssetGuid = uuid.into();
        let uuid_back: Uuid = guid.into();
        assert_eq!(uuid, uuid_back);

        let bytes = [1u8; 16];
        let guid: AssetGuid = bytes.into();
        assert_eq!(guid.as_bytes(), &bytes);
    }

    #[test]
    fn test_guid_hash() {
        use std::collections::HashSet;
        let guid1 = AssetGuid::new();
        let guid2 = AssetGuid::new();
        let guid1_copy = AssetGuid::from_bytes(*guid1.as_bytes());

        let mut set = HashSet::new();
        set.insert(guid1);
        set.insert(guid2);
        set.insert(guid1_copy);

        assert_eq!(set.len(), 2);
        assert!(set.contains(&guid1));
        assert!(set.contains(&guid2));
    }

    #[test]
    fn test_guid_serde() {
        let guid = AssetGuid::new();
        let json = serde_json::to_string(&guid).expect("should serialize");
        let deserialized: AssetGuid = serde_json::from_str(&json).expect("should deserialize");
        assert_eq!(guid, deserialized);
    }
}
