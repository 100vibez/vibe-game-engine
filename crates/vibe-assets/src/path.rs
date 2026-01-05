//! Asset path types for referencing assets by location.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A path to an asset file, relative to the assets directory.
///
/// Asset paths are always stored as forward-slash separated strings,
/// regardless of the host platform. This ensures portability across
/// different operating systems and serialization formats.
///
/// # Examples
///
/// ```
/// use vibe_assets::AssetPath;
///
/// let path = AssetPath::new("models/hero.glb");
/// assert_eq!(path.as_str(), "models/hero.glb");
/// assert_eq!(path.extension(), Some("glb"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AssetPath(String);

impl AssetPath {
    /// Creates a new asset path from a string.
    ///
    /// The path is normalized to use forward slashes.
    pub fn new(path: impl Into<String>) -> Self {
        let path = path.into();
        // Normalize backslashes to forward slashes
        let normalized = path.replace('\\', "/");
        Self(normalized)
    }

    /// Gets the path as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Gets the file extension, if any.
    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        self.0.rsplit_once('.').map(|(_, ext)| ext)
    }

    /// Gets the file name (last component of the path).
    #[must_use]
    pub fn file_name(&self) -> Option<&str> {
        self.0
            .rsplit_once('/')
            .map(|(_, name)| name)
            .or(Some(&self.0))
    }

    /// Gets the parent directory path.
    #[must_use]
    pub fn parent(&self) -> Option<AssetPath> {
        self.0
            .rsplit_once('/')
            .map(|(parent, _)| AssetPath(parent.to_string()))
    }

    /// Joins this path with another path segment.
    #[must_use]
    pub fn join(&self, segment: &str) -> AssetPath {
        if self.0.is_empty() {
            AssetPath::new(segment)
        } else {
            AssetPath::new(format!("{}/{}", self.0, segment))
        }
    }

    /// Converts the asset path to a native `PathBuf` for file system operations.
    #[must_use]
    pub fn to_path_buf(&self, base: &Path) -> PathBuf {
        base.join(&self.0)
    }
}

impl From<&str> for AssetPath {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

impl From<String> for AssetPath {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}

impl std::fmt::Display for AssetPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The type of asset, determined by file extension or content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssetType {
    /// 3D mesh data (GLTF, GLB)
    Mesh,
    /// Image texture (PNG, JPG, WebP)
    Texture,
    /// Material definition
    Material,
    /// Scene file
    Scene,
    /// Script file (Rhai)
    Script,
    /// Audio file (OGG, WAV, MP3)
    Audio,
    /// Unknown asset type
    Unknown,
}

impl AssetType {
    /// Determines the asset type from a file extension.
    #[must_use]
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_lowercase().as_str() {
            "gltf" | "glb" => Self::Mesh,
            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga" => Self::Texture,
            "mat" | "material" => Self::Material,
            "scene" | "scn" => Self::Scene,
            "rhai" => Self::Script,
            "ogg" | "wav" | "mp3" | "flac" => Self::Audio,
            _ => Self::Unknown,
        }
    }

    /// Determines the asset type from an asset path.
    pub fn from_path(path: &AssetPath) -> Self {
        path.extension().map_or(Self::Unknown, Self::from_extension)
    }
}

/// Metadata about an asset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetMeta {
    /// Path to the asset file
    pub path: AssetPath,
    /// Type of asset
    pub asset_type: AssetType,
    /// Last modification timestamp (Unix timestamp in seconds)
    pub last_modified: Option<u64>,
    /// File size in bytes
    pub size: Option<u64>,
}

impl AssetMeta {
    /// Creates new asset metadata.
    #[must_use]
    pub fn new(path: AssetPath) -> Self {
        let asset_type = AssetType::from_path(&path);
        Self {
            path,
            asset_type,
            last_modified: None,
            size: None,
        }
    }

    /// Creates asset metadata with full information.
    #[must_use]
    pub fn with_info(path: AssetPath, last_modified: u64, size: u64) -> Self {
        let asset_type = AssetType::from_path(&path);
        Self {
            path,
            asset_type,
            last_modified: Some(last_modified),
            size: Some(size),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asset_path_new() {
        let path = AssetPath::new("models/hero.glb");
        assert_eq!(path.as_str(), "models/hero.glb");
    }

    #[test]
    fn test_asset_path_normalize() {
        let path = AssetPath::new("models\\hero.glb");
        assert_eq!(path.as_str(), "models/hero.glb");
    }

    #[test]
    fn test_asset_path_extension() {
        let path = AssetPath::new("textures/brick.png");
        assert_eq!(path.extension(), Some("png"));

        let no_ext = AssetPath::new("README");
        assert_eq!(no_ext.extension(), None);
    }

    #[test]
    fn test_asset_path_file_name() {
        let path = AssetPath::new("models/characters/hero.glb");
        assert_eq!(path.file_name(), Some("hero.glb"));
    }

    #[test]
    fn test_asset_path_parent() {
        let path = AssetPath::new("models/characters/hero.glb");
        let parent = path.parent().unwrap();
        assert_eq!(parent.as_str(), "models/characters");
    }

    #[test]
    fn test_asset_path_join() {
        let base = AssetPath::new("models");
        let joined = base.join("hero.glb");
        assert_eq!(joined.as_str(), "models/hero.glb");
    }

    #[test]
    fn test_asset_type_from_extension() {
        assert_eq!(AssetType::from_extension("glb"), AssetType::Mesh);
        assert_eq!(AssetType::from_extension("GLTF"), AssetType::Mesh);
        assert_eq!(AssetType::from_extension("png"), AssetType::Texture);
        assert_eq!(AssetType::from_extension("ogg"), AssetType::Audio);
        assert_eq!(AssetType::from_extension("rhai"), AssetType::Script);
        assert_eq!(AssetType::from_extension("xyz"), AssetType::Unknown);
    }

    #[test]
    fn test_asset_type_from_path() {
        let path = AssetPath::new("models/hero.glb");
        assert_eq!(AssetType::from_path(&path), AssetType::Mesh);
    }
}
