//! The import settings in a `.vmeta` file.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{vmeta_path_for, VMeta, VMetaError};
use crate::{
    AssetReader, NormalBits, NormalGreen, PictureCompression, TextureEdges, TextureFilter,
};

/// Import settings for the asset pipeline.
///
/// This struct contains settings that control how an asset is imported
/// and processed. Different asset types use different subsets of these settings.
///
/// When a game loads a picture or a model, the engine reads [`Self::normal_green`],
/// [`Self::normal_bits`], [`Self::filter`], [`Self::edges`], [`Self::generate_mips`] and
/// [`Self::compression`]. Those
/// of a model are for the pictures inside its file. Of a model, it also reads
/// [`Self::emissive_luminance`] and [`Self::lod_sizes`]. The other settings have no effect there.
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

    /// Whether the textures of a picture have smaller versions (mipmaps). Without it, they do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generate_mips: Option<bool>,

    /// Whether the textures of a picture are compressed for the GPU. Without it, they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compression: Option<PictureCompression>,

    /// What is drawn between the pixels of a picture. Without it, a mix of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<TextureFilter>,

    /// What is outside the edges of a picture. Without it, the picture again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edges: Option<TextureEdges>,

    /// Maximum texture dimension.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size: Option<u32>,

    /// Where green points in a normal map. Without it, up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal_green: Option<NormalGreen>,

    /// How many bits each channel of a normal map keeps. Without it, as many as the file has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal_bits: Option<NormalBits>,

    // Mesh settings
    /// Whether to generate LOD levels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generate_lods: Option<bool>,

    /// Number of LOD levels to generate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lod_levels: Option<u32>,

    /// The size of a model on the screen at which each of its levels of detail gives way to the
    /// next, as a part of the height of the picture. One number more than there are changes says
    /// when the model is not drawn at all. Without it, each level takes over at half of the
    /// size before, from 0.5 on (REQ-RND-155).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lod_sizes: Option<Vec<f32>>,

    /// Whether to quantize vertices for compression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantize_vertices: Option<bool>,

    /// Whether to import embedded materials from mesh files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_materials: Option<bool>,

    /// The luminance in cd/m² of an emissive value of 1 in a model file. Without it, the value
    /// of the program that wrote the file (REQ-RND-059).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emissive_luminance: Option<f32>,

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

impl VMeta {
    /// Reads the metadata beside the file of an asset through `reader`. `None` when there is
    /// none.
    ///
    /// # Errors
    ///
    /// When the file is there and cannot be read, or is not a valid `.vmeta`. The error names
    /// the file.
    pub(crate) fn beside(
        reader: &AssetReader,
        file: impl AsRef<Path>,
    ) -> Result<Option<Self>, VMetaError> {
        let path = vmeta_path_for(file);
        let failed = |source| VMetaError::ReadFailed {
            path: path.clone(),
            source,
        };
        let bytes = match reader.read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(failed(error)),
        };
        let text = String::from_utf8(bytes)
            .map_err(|error| failed(io::Error::new(io::ErrorKind::InvalidData, error)))?;
        Self::read(&text, &path).map(Some)
    }
}

impl ImportSettings {
    /// Reads the settings in the `.vmeta` file beside the file of an asset, through `reader`.
    /// `None` when there is no such file.
    ///
    /// ```
    /// use std::io;
    /// use std::path::Path;
    /// use vibe_assets::{AssetReader, ImportSettings, NormalGreen};
    ///
    /// let reader = AssetReader::new(|file: &Path| match file.to_str() {
    ///     Some("wall_normal.png.vmeta") => Ok(br#"{
    ///         "schema_version": 1,
    ///         "guid": "550e8400-e29b-41d4-a716-446655440000",
    ///         "type": "texture2d",
    ///         "import": { "normal_green": "down" }
    ///     }"#.to_vec()),
    ///     _ => Err(io::ErrorKind::NotFound.into()),
    /// });
    /// let settings = ImportSettings::beside(&reader, "wall_normal.png").expect("it is valid");
    /// let settings = settings.expect("there is a file with settings");
    /// assert_eq!(settings.normal_green, Some(NormalGreen::Down));
    /// assert!(ImportSettings::beside(&reader, "wall.png").expect("no file").is_none());
    /// ```
    ///
    /// # Errors
    ///
    /// When the file is there and cannot be read, or is not a valid `.vmeta`. The error names
    /// the file.
    pub fn beside(
        reader: &AssetReader,
        file: impl AsRef<Path>,
    ) -> Result<Option<Self>, VMetaError> {
        Ok(VMeta::beside(reader, file)?.map(|metadata| metadata.import))
    }

    /// Create default texture import settings.
    #[must_use]
    pub fn texture() -> Self {
        Self {
            importer: Some("texture".to_string()),
            srgb: Some(true),
            generate_mips: Some(true),
            compression: Some(PictureCompression::Blocks),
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
