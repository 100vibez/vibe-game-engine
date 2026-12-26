//! Asset path types for referencing assets by location.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::IdentityName;

/// The name of an asset: the path of its file, relative to the asset root, in one spelling.
///
/// Two texts that differ only in spelling give the same path, so that one file is one asset
/// (REQ-ASSET-002). The parts are separated by `/` on every platform, a backslash is read as a
/// separator, and the parts `.`, `..` and empty ones are worked out. The case of letters is
/// kept. Only the text is looked at, never the file system.
///
/// # Examples
///
/// ```
/// use vibe_assets::AssetPath;
///
/// let path = AssetPath::new("./models\\old/../hero.glb");
/// assert_eq!(path.as_str(), "models/hero.glb");
/// assert_eq!(path.extension(), Some("glb"));
/// assert_eq!(AssetPath::new("../shared/a.png").as_str(), "../shared/a.png");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AssetPath(String);

impl AssetPath {
    /// Creates the path of a text, in its one spelling.
    ///
    /// A name with an identity ([`IdentityName`](crate::IdentityName)) is not a path, and is
    /// kept as it is without its hint, so that one identity has one spelling.
    pub fn new(path: impl Into<String>) -> Self {
        let text = path.into();
        if let Some(Ok(identity)) = IdentityName::parse(&text) {
            return Self(identity.without_hint().to_string());
        }
        let text = text.replace('\\', "/");
        let rooted = text.starts_with('/');
        let mut parts: Vec<&str> = Vec::new();
        for part in text.split('/') {
            match part {
                "" | "." => {}
                ".." if parts.last().is_some_and(|last| *last != "..") => {
                    parts.pop();
                }
                // Nothing is above the root of the file system.
                ".." if rooted => {}
                _ => parts.push(part),
            }
        }
        let joined = parts.join("/");
        Self(if rooted { format!("/{joined}") } else { joined })
    }

    /// Whether the path names a place of the file system and not one under the asset root.
    #[must_use]
    pub fn is_absolute(&self) -> bool {
        self.0.starts_with('/') || Path::new(&self.0).is_absolute()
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

    /// The file of the path under the folder `base`. An absolute path is given as it is.
    #[must_use]
    pub fn to_path_buf(&self, base: &Path) -> PathBuf {
        if self.is_absolute() {
            return PathBuf::from(&self.0);
        }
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
    /// Image texture (PNG, JPG, WebP), and a sky picture (HDR, EXR)
    Texture,
    /// Material definition
    Material,
    /// Scene file
    Scene,
    /// Script file (Rhai)
    Script,
    /// Audio file (OGG, WAV, MP3)
    Audio,
    /// Font file (TTF, OTF)
    Font,
    /// The pictures of a sheet and its animations (`.vsheet`)
    SpriteSheet,
    /// A map of tiles (`.vtiles`)
    TileMap,
    /// The parameters of a surface (`.vsurface`)
    Surface,
    /// Unknown asset type
    Unknown,
}

/// Numeric asset type identifier for pack format.
///
/// IMPORTANT: Never reorder existing values - only append new ones.
/// These values are serialized to binary files.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AssetTypeId {
    #[default]
    Unknown = 0,
    Texture2D = 1,
    TextureCube = 2,
    Mesh = 3,
    Material = 4,
    Shader = 5,
    Audio = 6,
    Scene = 7,
    // 8 was the id of a type that is gone. It is not given to another type.
    Animation = 9,
    BufferBlob = 10,
    Font = 11,
    SpriteSheet = 12,
    TileMap = 13,
    Surface = 14,
}

impl AssetTypeId {
    /// Convert from raw u16 value.
    #[must_use]
    pub fn from_u16(value: u16) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::Texture2D),
            2 => Some(Self::TextureCube),
            3 => Some(Self::Mesh),
            4 => Some(Self::Material),
            5 => Some(Self::Shader),
            6 => Some(Self::Audio),
            7 => Some(Self::Scene),
            9 => Some(Self::Animation),
            10 => Some(Self::BufferBlob),
            11 => Some(Self::Font),
            12 => Some(Self::SpriteSheet),
            13 => Some(Self::TileMap),
            14 => Some(Self::Surface),
            _ => None,
        }
    }

    /// Convert to raw u16 value.
    #[must_use]
    pub fn to_u16(self) -> u16 {
        self as u16
    }
}

impl TryFrom<u16> for AssetTypeId {
    type Error = ();

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::from_u16(value).ok_or(())
    }
}

impl From<AssetTypeId> for u16 {
    fn from(id: AssetTypeId) -> Self {
        id as u16
    }
}

impl From<AssetType> for AssetTypeId {
    fn from(asset_type: AssetType) -> Self {
        match asset_type {
            AssetType::Texture => AssetTypeId::Texture2D,
            AssetType::Mesh => AssetTypeId::Mesh,
            AssetType::Material => AssetTypeId::Material,
            AssetType::Scene => AssetTypeId::Scene,
            AssetType::Script => AssetTypeId::Shader, // Map Script to Shader
            AssetType::Audio => AssetTypeId::Audio,
            AssetType::Font => AssetTypeId::Font,
            AssetType::SpriteSheet => AssetTypeId::SpriteSheet,
            AssetType::TileMap => AssetTypeId::TileMap,
            AssetType::Surface => AssetTypeId::Surface,
            AssetType::Unknown => AssetTypeId::Unknown,
        }
    }
}

impl From<AssetTypeId> for AssetType {
    fn from(id: AssetTypeId) -> Self {
        match id {
            AssetTypeId::Texture2D | AssetTypeId::TextureCube => AssetType::Texture,
            AssetTypeId::Mesh => AssetType::Mesh,
            AssetTypeId::Material => AssetType::Material,
            AssetTypeId::Shader => AssetType::Script,
            AssetTypeId::Audio => AssetType::Audio,
            AssetTypeId::Scene => AssetType::Scene,
            AssetTypeId::Font => AssetType::Font,
            AssetTypeId::SpriteSheet => AssetType::SpriteSheet,
            AssetTypeId::TileMap => AssetType::TileMap,
            AssetTypeId::Surface => AssetType::Surface,
            AssetTypeId::Animation | AssetTypeId::BufferBlob | AssetTypeId::Unknown => {
                AssetType::Unknown
            }
        }
    }
}

impl AssetType {
    /// Determines the asset type from a file extension.
    #[must_use]
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_lowercase().as_str() {
            "gltf" | "glb" => Self::Mesh,
            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga" | "hdr" | "exr" => Self::Texture,
            "vscene" => Self::Scene,
            "ogg" | "wav" | "mp3" | "flac" | "vsound" => Self::Audio,
            "ttf" | "otf" => Self::Font,
            "vsheet" => Self::SpriteSheet,
            "vtiles" => Self::TileMap,
            "vsurface" => Self::Surface,
            _ => Self::Unknown,
        }
    }

    /// Determines the asset type from an asset path.
    #[must_use]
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
        assert_eq!(AssetType::from_extension("xyz"), AssetType::Unknown);
    }

    // REQ-AUDIO-011, criterion 6
    #[test]
    fn req_audio_011_a_vsound_file_is_a_sound() {
        assert_eq!(AssetType::from_extension("vsound"), AssetType::Audio);
        assert_eq!(AssetType::from_extension("VSOUND"), AssetType::Audio);
        let of = |path: &str| AssetType::from_path(&AssetPath::new(path));
        assert_eq!(of("sounds/jump.vsound"), AssetType::Audio);
    }

    #[test]
    fn req_scene_032_a_scene_is_known_from_its_ending() {
        assert_eq!(AssetType::from_extension("vscene"), AssetType::Scene);
        assert_eq!(AssetType::from_extension("VSCENE"), AssetType::Scene);
        let of = |path: &str| AssetType::from_path(&AssetPath::new(path));
        assert_eq!(of("scenes/level.vscene"), AssetType::Scene);
        // The ending of before is general JSON, and not a scene.
        assert_eq!(of("scenes/level.scene.json"), AssetType::Unknown);
        // Endings that nothing reads or writes are not known.
        for ending in ["scene", "scn", "mat", "material", "rhai", "json"] {
            assert_eq!(
                AssetType::from_extension(ending),
                AssetType::Unknown,
                "{ending}"
            );
        }
    }

    #[test]
    fn test_asset_type_from_path() {
        let path = AssetPath::new("models/hero.glb");
        assert_eq!(AssetType::from_path(&path), AssetType::Mesh);
    }

    #[test]
    fn test_asset_type_id_values() {
        // Values must be stable
        assert_eq!(AssetTypeId::Unknown as u16, 0);
        assert_eq!(AssetTypeId::Texture2D as u16, 1);
        assert_eq!(AssetTypeId::TextureCube as u16, 2);
        assert_eq!(AssetTypeId::Mesh as u16, 3);
        assert_eq!(AssetTypeId::Material as u16, 4);
        assert_eq!(AssetTypeId::Shader as u16, 5);
        assert_eq!(AssetTypeId::Audio as u16, 6);
        assert_eq!(AssetTypeId::Scene as u16, 7);
        assert_eq!(AssetTypeId::from_u16(8), None);
        assert_eq!(AssetTypeId::Animation as u16, 9);
        assert_eq!(AssetTypeId::BufferBlob as u16, 10);
    }

    #[test]
    fn test_asset_type_id_from_u16() {
        assert_eq!(AssetTypeId::from_u16(0), Some(AssetTypeId::Unknown));
        assert_eq!(AssetTypeId::from_u16(1), Some(AssetTypeId::Texture2D));
        assert_eq!(AssetTypeId::from_u16(100), None);
    }

    #[test]
    fn test_asset_type_to_id_conversion() {
        assert_eq!(
            AssetTypeId::from(AssetType::Texture),
            AssetTypeId::Texture2D
        );
        assert_eq!(AssetTypeId::from(AssetType::Mesh), AssetTypeId::Mesh);
        assert_eq!(AssetTypeId::from(AssetType::Unknown), AssetTypeId::Unknown);
    }

    #[test]
    fn test_asset_type_id_to_type_conversion() {
        assert_eq!(AssetType::from(AssetTypeId::Texture2D), AssetType::Texture);
        assert_eq!(
            AssetType::from(AssetTypeId::TextureCube),
            AssetType::Texture
        );
        assert_eq!(AssetType::from(AssetTypeId::Mesh), AssetType::Mesh);
    }

    #[test]
    fn test_asset_type_id_default() {
        assert_eq!(AssetTypeId::default(), AssetTypeId::Unknown);
    }
}
