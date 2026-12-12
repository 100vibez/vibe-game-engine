//! Asset metadata (.vmeta) sidecar file support.
//!
//! Every source asset has a corresponding `.vmeta` file that stores:
//! - Persistent GUID for stable asset identity
//! - Asset type information
//! - Import settings for the asset pipeline
//!
//! The `.vmeta` file is JSON (REQ-ASSET-016), indented and with its fields in a fixed
//! order. No other syntax is read: a file that is not this JSON is an error that names it,
//! and it is not replaced by a new one, which would give the asset a new GUID.
//!
//! # File Format
//!
//! ```json
//! {
//!   "schema_version": 1,
//!   "guid": "9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1",
//!   "source_path": "Content/Textures/wood.png",
//!   "type": "texture2d",
//!   "import": {
//!     "importer": "texture",
//!     "srgb": true
//!   }
//! }
//! ```
//!
//! # Examples
//!
//! Creating and serializing `VMeta`:
//!
//! ```
//! use vibe_assets::{VMeta, AssetGuid, AssetTypeId, ImportSettings};
//!
//! // Create VMeta with a generated GUID
//! let mut vmeta = VMeta::generate("textures/brick.png", AssetTypeId::Texture2D);
//!
//! // Configure import settings
//! vmeta.import = ImportSettings::texture();
//!
//! // Write it as JSON
//! let json = vmeta.to_json().expect("the metadata is written");
//! assert!(json.contains("texture2d"));
//! ```
//!
//! Reading JSON:
//!
//! ```
//! use vibe_assets::{VMeta, AssetTypeId};
//!
//! let json = r#"{
//!   "schema_version": 1,
//!   "guid": "550e8400-e29b-41d4-a716-446655440000",
//!   "source_path": "models/hero.glb",
//!   "type": "mesh"
//! }"#;
//!
//! let vmeta = VMeta::from_json(json).expect("the metadata is read");
//! assert_eq!(vmeta.source_path, "models/hero.glb");
//! assert_eq!(vmeta.parsed_asset_type_id(), AssetTypeId::Mesh);
//! ```
//!
//! Using the `vmeta_path_for` helper:
//!
//! ```
//! use vibe_assets::vmeta_path_for;
//!
//! let vmeta_path = vmeta_path_for("Content/Textures/wood.png");
//! assert_eq!(vmeta_path.to_str().unwrap(), "Content/Textures/wood.png.vmeta");
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::guid::AssetGuid;
use crate::path::{AssetType, AssetTypeId};

/// Current schema version for .vmeta files.
pub const VMETA_SCHEMA_VERSION: u32 = 1;

/// File extension for asset metadata files.
pub const VMETA_EXTENSION: &str = "vmeta";

/// Errors that can occur when working with .vmeta files.
#[derive(Debug, Error)]
pub enum VMetaError {
    /// Failed to read the .vmeta file from disk.
    #[error("Failed to read vmeta file '{path}': {source}")]
    ReadFailed {
        /// Path to the file.
        path: PathBuf,
        /// Underlying IO error.
        #[source]
        source: std::io::Error,
    },

    /// Failed to write the .vmeta file to disk.
    #[error("Failed to write vmeta file '{path}': {source}")]
    WriteFailed {
        /// Path to the file.
        path: PathBuf,
        /// Underlying IO error.
        #[source]
        source: std::io::Error,
    },

    /// The .vmeta file is not the JSON that the engine writes.
    #[error(
        "The vmeta file '{path}' is not the JSON that the engine writes: {source}. \
         It is left as it is, and its asset gets no new GUID"
    )]
    ParseFailed {
        /// Path to the file.
        path: PathBuf,
        /// Underlying parse error.
        #[source]
        source: serde_json::Error,
    },

    /// Failed to write the .vmeta data as JSON.
    #[error("Failed to serialize vmeta: {0}")]
    SerializeFailed(#[from] serde_json::Error),

    /// The .vmeta file has an unsupported schema version.
    #[error("Unsupported vmeta schema version {version} (expected <= {expected})")]
    UnsupportedVersion {
        /// Version found in the file.
        version: u32,
        /// Maximum supported version.
        expected: u32,
    },

    /// The .vmeta file does not exist.
    #[error("VMeta file not found: {0}")]
    NotFound(PathBuf),
}

/// Asset metadata stored in a .vmeta sidecar file.
///
/// `VMeta` files are created alongside source assets to track their stable GUID
/// and import settings. The GUID persists across renames and moves, enabling
/// stable references between assets.
///
/// # Examples
///
/// ```
/// use vibe_assets::{VMeta, AssetGuid, AssetTypeId};
///
/// // Create with explicit GUID
/// let guid = AssetGuid::new();
/// let vmeta = VMeta::new(guid, "textures/wood.png", AssetTypeId::Texture2D);
/// assert_eq!(vmeta.guid, guid);
///
/// // Create with auto-generated GUID
/// let vmeta = VMeta::generate("models/hero.glb", AssetTypeId::Mesh);
/// assert!(!vmeta.guid.is_zero());
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VMeta {
    /// Schema version for migration support.
    pub schema_version: u32,

    /// Persistent GUID for this asset.
    pub guid: AssetGuid,

    /// Path to the source asset, relative to the project root.
    pub source_path: String,

    /// Asset type identifier.
    #[serde(rename = "type")]
    pub asset_type: String,

    /// Import settings for the asset pipeline.
    #[serde(default)]
    pub import: ImportSettings,
}

impl VMeta {
    /// Create a new `VMeta` with default import settings using `AssetTypeId`.
    #[must_use]
    pub fn new(
        guid: AssetGuid,
        source_path: impl Into<String>,
        asset_type_id: AssetTypeId,
    ) -> Self {
        Self {
            schema_version: VMETA_SCHEMA_VERSION,
            guid,
            source_path: source_path.into(),
            asset_type: asset_type_id_to_string(asset_type_id),
            import: ImportSettings::default(),
        }
    }

    /// Create a new `VMeta` from `AssetType` (less precise).
    #[must_use]
    pub fn from_asset_type(
        guid: AssetGuid,
        source_path: impl Into<String>,
        asset_type: AssetType,
    ) -> Self {
        Self::new(guid, source_path, AssetTypeId::from(asset_type))
    }

    /// Create a new `VMeta` with a generated GUID.
    #[must_use]
    pub fn generate(source_path: impl Into<String>, asset_type_id: AssetTypeId) -> Self {
        Self::new(AssetGuid::new(), source_path, asset_type_id)
    }

    /// Create a new `VMeta` with a generated GUID from `AssetType`.
    #[must_use]
    pub fn generate_from_asset_type(source_path: impl Into<String>, asset_type: AssetType) -> Self {
        Self::from_asset_type(AssetGuid::new(), source_path, asset_type)
    }

    /// Load a `VMeta` from a file.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read, parsed, or has an unsupported version.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, VMetaError> {
        let path = path.as_ref();

        if !path.exists() {
            return Err(VMetaError::NotFound(path.to_path_buf()));
        }

        let content = fs::read_to_string(path).map_err(|source| VMetaError::ReadFailed {
            path: path.to_path_buf(),
            source,
        })?;

        Self::read(&content, path)
    }

    /// Reads the JSON of a `.vmeta`. `path` is the file that an error names.
    fn read(content: &str, path: &Path) -> Result<Self, VMetaError> {
        let vmeta: Self = serde_json::from_str(content).map_err(|source| {
            let path = path.to_path_buf();
            VMetaError::ParseFailed { path, source }
        })?;

        if vmeta.schema_version > VMETA_SCHEMA_VERSION {
            return Err(VMetaError::UnsupportedVersion {
                version: vmeta.schema_version,
                expected: VMETA_SCHEMA_VERSION,
            });
        }

        Ok(vmeta)
    }

    /// Save this `VMeta` to a file.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be written or the data cannot be serialized.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), VMetaError> {
        let path = path.as_ref();
        let content = self.to_json()?;

        fs::write(path, content).map_err(|source| VMetaError::WriteFailed {
            path: path.to_path_buf(),
            source,
        })?;

        Ok(())
    }

    /// The JSON of a `.vmeta` file. The same metadata gives the same text.
    ///
    /// # Errors
    ///
    /// Returns an error if serialization fails.
    pub fn to_json(&self) -> Result<String, VMetaError> {
        let mut json = serde_json::to_string_pretty(self)?;
        json.push('\n');
        Ok(json)
    }

    /// Reads a `VMeta` from the JSON of a `.vmeta` file.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not that JSON or the version is unsupported.
    pub fn from_json(content: &str) -> Result<Self, VMetaError> {
        Self::read(content, Path::new("<string>"))
    }

    /// Get the parsed asset type ID (precise type).
    #[must_use]
    pub fn parsed_asset_type_id(&self) -> AssetTypeId {
        string_to_asset_type_id(&self.asset_type)
    }

    /// Get the parsed asset type (coarse type, for compatibility).
    #[must_use]
    pub fn parsed_asset_type(&self) -> AssetType {
        AssetType::from(self.parsed_asset_type_id())
    }
}

/// Import settings for the asset pipeline.
///
/// This struct contains settings that control how an asset is imported
/// and processed. Different asset types use different subsets of these settings.
///
/// # Examples
///
/// ```
/// use vibe_assets::ImportSettings;
///
/// // Use preset for textures
/// let tex_settings = ImportSettings::texture();
/// assert_eq!(tex_settings.srgb, Some(true));
/// assert_eq!(tex_settings.generate_mips, Some(true));
///
/// // Use preset for meshes
/// let mesh_settings = ImportSettings::mesh();
/// assert_eq!(mesh_settings.generate_lods, Some(true));
///
/// // Use preset for audio
/// let audio_settings = ImportSettings::audio();
/// assert_eq!(audio_settings.sample_rate, Some(44100));
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportSettings {
    /// Importer to use (e.g., "texture", "mesh", "audio", "scene").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub importer: Option<String>,

    // Texture settings
    /// Whether the texture uses sRGB color space.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub srgb: Option<bool>,

    /// Whether to generate mipmaps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generate_mips: Option<bool>,

    /// Compression format (e.g., "bc7", "astc", "etc2", "none").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compression: Option<String>,

    /// Maximum texture dimension.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size: Option<u32>,

    // Mesh settings
    /// Whether to generate LOD levels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generate_lods: Option<bool>,

    /// Number of LOD levels to generate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lod_levels: Option<u32>,

    /// Whether to quantize vertices for compression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantize_vertices: Option<bool>,

    /// Whether to import embedded materials from mesh files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_materials: Option<bool>,

    // Audio settings
    /// Whether to stream audio from disk rather than loading fully.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub streaming: Option<bool>,

    /// Target sample rate for audio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_rate: Option<u32>,

    /// Number of audio channels (1 = mono, 2 = stereo).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<u32>,
}

impl ImportSettings {
    /// Create default texture import settings.
    #[must_use]
    pub fn texture() -> Self {
        Self {
            importer: Some("texture".to_string()),
            srgb: Some(true),
            generate_mips: Some(true),
            compression: Some("bc7".to_string()),
            ..Default::default()
        }
    }

    /// Create default mesh import settings.
    #[must_use]
    pub fn mesh() -> Self {
        Self {
            importer: Some("mesh".to_string()),
            generate_lods: Some(true),
            lod_levels: Some(4),
            quantize_vertices: Some(true),
            import_materials: Some(true),
            ..Default::default()
        }
    }

    /// Create default audio import settings.
    #[must_use]
    pub fn audio() -> Self {
        Self {
            importer: Some("audio".to_string()),
            streaming: Some(false),
            sample_rate: Some(44100),
            channels: Some(2),
            ..Default::default()
        }
    }

    /// Create default scene import settings.
    #[must_use]
    pub fn scene() -> Self {
        Self {
            importer: Some("scene".to_string()),
            ..Default::default()
        }
    }
}

/// Compute the .vmeta file path for a given asset path.
///
/// # Examples
///
/// ```
/// use vibe_assets::vmeta_path_for;
///
/// let vmeta_path = vmeta_path_for("Content/Textures/wood.png");
/// assert_eq!(vmeta_path.to_str().unwrap(), "Content/Textures/wood.png.vmeta");
/// ```
#[must_use]
pub fn vmeta_path_for(asset_path: impl AsRef<Path>) -> PathBuf {
    let asset_path = asset_path.as_ref();
    let mut vmeta_path = asset_path.as_os_str().to_owned();
    vmeta_path.push(".");
    vmeta_path.push(VMETA_EXTENSION);
    PathBuf::from(vmeta_path)
}

/// Check if a .vmeta file exists for the given asset path.
#[must_use]
pub fn vmeta_exists(asset_path: impl AsRef<Path>) -> bool {
    vmeta_path_for(asset_path).exists()
}

/// Load or create a `VMeta` for an asset.
///
/// If a .vmeta file exists, it is loaded. Otherwise, a new one is created
/// with a generated GUID and saved to disk.
///
/// # Errors
///
/// Returns an error if reading/writing the .vmeta file fails.
pub fn load_or_create_vmeta(
    asset_path: impl AsRef<Path>,
    asset_type_id: AssetTypeId,
) -> Result<VMeta, VMetaError> {
    let asset_path = asset_path.as_ref();
    let vmeta_path = vmeta_path_for(asset_path);

    if vmeta_path.exists() {
        VMeta::load(&vmeta_path)
    } else {
        let source_path = asset_path.to_string_lossy().into_owned();
        let vmeta = VMeta::generate(source_path, asset_type_id);
        vmeta.save(&vmeta_path)?;
        Ok(vmeta)
    }
}

/// Load or create a `VMeta` using `AssetType` (less precise).
///
/// # Errors
///
/// Returns an error if reading/writing the .vmeta file fails.
pub fn load_or_create_vmeta_from_asset_type(
    asset_path: impl AsRef<Path>,
    asset_type: AssetType,
) -> Result<VMeta, VMetaError> {
    load_or_create_vmeta(asset_path, AssetTypeId::from(asset_type))
}

/// Convert an `AssetTypeId` to its string representation for .vmeta files.
fn asset_type_id_to_string(asset_type_id: AssetTypeId) -> String {
    match asset_type_id {
        AssetTypeId::Texture2D => "texture2d",
        AssetTypeId::TextureCube => "texturecube",
        AssetTypeId::Mesh => "mesh",
        AssetTypeId::Material => "material",
        AssetTypeId::Shader => "shader",
        AssetTypeId::Audio => "audio",
        AssetTypeId::Scene => "scene",
        AssetTypeId::Animation => "animation",
        AssetTypeId::BufferBlob => "buffer",
        AssetTypeId::Unknown => "unknown",
    }
    .to_string()
}

/// Parse an asset type string from a .vmeta file to `AssetTypeId`.
fn string_to_asset_type_id(s: &str) -> AssetTypeId {
    match s.to_lowercase().as_str() {
        "texture2d" | "texture" => AssetTypeId::Texture2D,
        "texturecube" | "cubemap" => AssetTypeId::TextureCube,
        "mesh" | "model" => AssetTypeId::Mesh,
        "material" => AssetTypeId::Material,
        "shader" | "script" => AssetTypeId::Shader,
        "audio" | "sound" => AssetTypeId::Audio,
        "scene" => AssetTypeId::Scene,
        "animation" | "anim" => AssetTypeId::Animation,
        "buffer" | "blob" => AssetTypeId::BufferBlob,
        _ => AssetTypeId::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn test_vmeta_new() {
        let guid = AssetGuid::new();
        let vmeta = VMeta::new(guid, "Content/Textures/wood.png", AssetTypeId::Texture2D);

        assert_eq!(vmeta.schema_version, VMETA_SCHEMA_VERSION);
        assert_eq!(vmeta.guid, guid);
        assert_eq!(vmeta.source_path, "Content/Textures/wood.png");
        assert_eq!(vmeta.asset_type, "texture2d");
    }

    #[test]
    fn test_vmeta_generate() {
        let vmeta = VMeta::generate("Content/Meshes/player.glb", AssetTypeId::Mesh);

        assert_eq!(vmeta.schema_version, VMETA_SCHEMA_VERSION);
        assert_eq!(vmeta.source_path, "Content/Meshes/player.glb");
        assert_eq!(vmeta.asset_type, "mesh");
    }

    #[test]
    fn test_vmeta_from_asset_type() {
        let vmeta =
            VMeta::generate_from_asset_type("Content/Textures/wood.png", AssetType::Texture);

        assert_eq!(vmeta.schema_version, VMETA_SCHEMA_VERSION);
        assert_eq!(vmeta.source_path, "Content/Textures/wood.png");
        // AssetType::Texture maps to AssetTypeId::Texture2D
        assert_eq!(vmeta.asset_type, "texture2d");
    }

    #[test]
    fn test_vmeta_roundtrip_json() {
        let vmeta = VMeta::generate("Content/Textures/wood.png", AssetTypeId::Texture2D);
        let json = vmeta.to_json().expect("Failed to serialize");
        let restored = VMeta::from_json(&json).expect("Failed to parse");

        assert_eq!(vmeta.guid, restored.guid);
        assert_eq!(vmeta.source_path, restored.source_path);
        assert_eq!(vmeta.asset_type, restored.asset_type);
    }

    #[test]
    fn test_vmeta_save_load() {
        let temp_file = NamedTempFile::new().expect("Failed to create temp file");
        let path = temp_file.path().to_path_buf();

        // Close the file handle so we can write to it
        drop(temp_file);

        let vmeta = VMeta::generate("Content/Audio/music.ogg", AssetTypeId::Audio);
        vmeta.save(&path).expect("Failed to save");

        let loaded = VMeta::load(&path).expect("Failed to load");

        assert_eq!(vmeta.guid, loaded.guid);
        assert_eq!(vmeta.source_path, loaded.source_path);
        assert_eq!(vmeta.asset_type, loaded.asset_type);

        // Cleanup
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_vmeta_not_found() {
        let result = VMeta::load("/nonexistent/path/file.vmeta");
        assert!(matches!(result, Err(VMetaError::NotFound(_))));
    }

    #[test]
    fn test_vmeta_unsupported_version() {
        let content = r#"{
  "schema_version": 999,
  "guid": "9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1",
  "source_path": "Content/test.png",
  "type": "texture2d"
}"#;
        let result = VMeta::from_json(content);
        assert!(matches!(
            result,
            Err(VMetaError::UnsupportedVersion { version: 999, .. })
        ));
    }

    #[test]
    fn test_vmeta_path_for() {
        assert_eq!(
            vmeta_path_for("Content/Textures/wood.png"),
            PathBuf::from("Content/Textures/wood.png.vmeta")
        );
        assert_eq!(
            vmeta_path_for("player.glb"),
            PathBuf::from("player.glb.vmeta")
        );
    }

    #[test]
    fn test_import_settings_texture() {
        let settings = ImportSettings::texture();
        assert_eq!(settings.importer, Some("texture".to_string()));
        assert_eq!(settings.srgb, Some(true));
        assert_eq!(settings.generate_mips, Some(true));
        assert_eq!(settings.compression, Some("bc7".to_string()));
    }

    #[test]
    fn test_import_settings_mesh() {
        let settings = ImportSettings::mesh();
        assert_eq!(settings.importer, Some("mesh".to_string()));
        assert_eq!(settings.generate_lods, Some(true));
        assert_eq!(settings.lod_levels, Some(4));
    }

    #[test]
    fn test_import_settings_audio() {
        let settings = ImportSettings::audio();
        assert_eq!(settings.importer, Some("audio".to_string()));
        assert_eq!(settings.streaming, Some(false));
        assert_eq!(settings.sample_rate, Some(44100));
    }

    #[test]
    fn test_asset_type_id_conversion() {
        assert_eq!(asset_type_id_to_string(AssetTypeId::Texture2D), "texture2d");
        assert_eq!(asset_type_id_to_string(AssetTypeId::Mesh), "mesh");
        assert_eq!(asset_type_id_to_string(AssetTypeId::Audio), "audio");
        assert_eq!(asset_type_id_to_string(AssetTypeId::Scene), "scene");
        assert_eq!(asset_type_id_to_string(AssetTypeId::Animation), "animation");

        assert_eq!(string_to_asset_type_id("texture2d"), AssetTypeId::Texture2D);
        assert_eq!(string_to_asset_type_id("texture"), AssetTypeId::Texture2D);
        assert_eq!(string_to_asset_type_id("mesh"), AssetTypeId::Mesh);
        assert_eq!(string_to_asset_type_id("model"), AssetTypeId::Mesh);
        assert_eq!(
            string_to_asset_type_id("unknown_type"),
            AssetTypeId::Unknown
        );
    }

    #[test]
    fn test_vmeta_with_import_settings() {
        let mut vmeta = VMeta::generate("Content/Textures/wood.png", AssetTypeId::Texture2D);
        vmeta.import = ImportSettings::texture();

        let json = vmeta.to_json().expect("Failed to serialize");
        assert!(json.contains("\"import\": {"));
        assert!(json.contains("\"importer\": \"texture\""));
        assert!(json.contains("\"srgb\": true"));
        assert!(json.contains("\"generate_mips\": true"));

        let restored = VMeta::from_json(&json).expect("Failed to parse");
        assert_eq!(restored.import.srgb, Some(true));
        assert_eq!(restored.import.generate_mips, Some(true));
    }

    #[test]
    fn test_vmeta_full_roundtrip() {
        let content = r#"{
  "schema_version": 1,
  "guid": "9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1",
  "source_path": "Content/Textures/wood.png",
  "type": "texture2d",
  "import": {
    "importer": "texture",
    "srgb": true,
    "generate_mips": true,
    "compression": "bc7",
    "max_size": 2048
  }
}"#;

        let vmeta = VMeta::from_json(content).expect("Failed to parse");
        assert_eq!(vmeta.source_path, "Content/Textures/wood.png");
        assert_eq!(vmeta.asset_type, "texture2d");
        assert_eq!(vmeta.import.importer, Some("texture".to_string()));
        assert_eq!(vmeta.import.srgb, Some(true));
        assert_eq!(vmeta.import.generate_mips, Some(true));
        assert_eq!(vmeta.import.compression, Some("bc7".to_string()));
        assert_eq!(vmeta.import.max_size, Some(2048));
    }

    #[test]
    fn test_vmeta_parsed_asset_type_id() {
        let vmeta = VMeta::generate("Content/Textures/wood.png", AssetTypeId::Texture2D);
        assert_eq!(vmeta.parsed_asset_type_id(), AssetTypeId::Texture2D);
        // The coarse AssetType should be Texture (mapped from Texture2D)
        assert_eq!(vmeta.parsed_asset_type(), AssetType::Texture);
    }

    #[test]
    fn test_vmeta_cubemap_type() {
        let vmeta = VMeta::generate("Content/Textures/skybox.hdr", AssetTypeId::TextureCube);
        assert_eq!(vmeta.asset_type, "texturecube");
        assert_eq!(vmeta.parsed_asset_type_id(), AssetTypeId::TextureCube);
        // Both Texture2D and TextureCube map to AssetType::Texture
        assert_eq!(vmeta.parsed_asset_type(), AssetType::Texture);
    }
}
