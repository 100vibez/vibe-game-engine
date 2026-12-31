//! The materials and textures of a model.

use std::borrow::Cow;
use std::path::PathBuf;

use crate::texture::{Texture, TextureError, TextureLoader};
use crate::AssetReader;

/// A texture of a model: a picture inside the model, or the name of a picture file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelTexture {
    /// Optional name of the texture.
    pub name: Option<String>,

    /// Encoded image data, such as the contents of a PNG file. Empty if the
    /// image is a separate file, or if it could not be read.
    pub data: Vec<u8>,

    /// MIME type of the image (e.g., "image/png", "image/jpeg").
    pub mime_type: Option<String>,

    /// Path of the image if it is a separate file. It is read by [`Self::decode`].
    pub path: Option<PathBuf>,

    /// Index of the image in the file. Textures can share an image.
    pub image_index: usize,
}

impl ModelTexture {
    /// Returns the encoded image, such as the contents of a PNG file. An image in a file
    /// of its own is read from the disk.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read.
    pub fn encoded(&self) -> Result<Cow<'_, [u8]>, TextureError> {
        self.encoded_with(&AssetReader::default())
    }

    /// Returns the encoded image, as [`Self::encoded`] does. An image in a file of its own
    /// is read through `reader` (REQ-ASSET-004).
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read.
    pub fn encoded_with(&self, reader: &AssetReader) -> Result<Cow<'_, [u8]>, TextureError> {
        Ok(match &self.path {
            Some(path) => Cow::Owned(reader.read(path)?),
            None => Cow::Borrowed(&self.data),
        })
    }

    /// Reads and decodes the image.
    ///
    /// # Errors
    ///
    /// Returns an error if the image is missing or cannot be decoded.
    pub fn decode(&self) -> Result<Texture, TextureError> {
        match &self.path {
            Some(path) => TextureLoader::load_from_file(path),
            None => TextureLoader::load_from_bytes(&self.data),
        }
    }
}

/// How a material uses the alpha of its base color.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum AlphaMode {
    /// Alpha is ignored and the surface is solid.
    #[default]
    Opaque,
    /// The surface has holes where alpha is below the cutoff.
    Mask {
        /// The alpha at which the surface begins.
        cutoff: f32,
    },
    /// The surface is blended with what is behind it.
    Blend,
}

/// A material of a model.
///
/// Texture indices point into [`Model::textures`](super::Model::textures).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelMaterial {
    /// Optional name of the material.
    pub name: Option<String>,

    /// Base color factor (RGBA).
    pub base_color: [f32; 4],

    /// Metallic factor (0.0 = dielectric, 1.0 = metallic).
    pub metallic: f32,

    /// Roughness factor (0.0 = smooth, 1.0 = rough).
    pub roughness: f32,

    /// Emissive color (RGB), each component from 0 to 1.
    pub emissive: [f32; 3],

    /// A factor without a unit that multiplies [`Self::emissive`]; 1 when the source has
    /// none. The unit of the product is
    /// [`Model::emissive_luminance`](super::Model::emissive_luminance) (REQ-RND-059).
    pub emissive_strength: f32,

    /// Fraction of light entering the surface that passes through it (REQ-RND-081).
    pub transmission: f32,
    /// Texture whose linear red channel multiplies the transmission factor.
    pub transmission_texture_index: Option<usize>,

    /// How much of a clear layer lies over the surface, such as the paint of a car
    /// (REQ-RND-152).
    pub clearcoat: f32,
    /// The roughness of the clear layer.
    pub clearcoat_roughness: f32,
    /// Texture whose linear red channel multiplies [`Self::clearcoat`], and whose green one
    /// multiplies [`Self::clearcoat_roughness`].
    pub clearcoat_texture_index: Option<usize>,
    /// Share of the light entering a thin surface that leaves it on the far side, spread
    /// evenly, as through a leaf or a sheet of paper: 0 for none, 1 for all of it
    /// (`KHR_materials_diffuse_transmission` of glTF, REQ-RND-154).
    pub diffuse_transmission: f32,
    /// Colour of the light that passes (RGB), which multiplies [`Self::diffuse_transmission`].
    pub diffuse_transmission_color: [f32; 3],
    /// Texture whose alpha multiplies [`Self::diffuse_transmission`]. It is the texture of
    /// [`Self::diffuse_transmission_color_texture_index`] when the material has both.
    pub diffuse_transmission_texture_index: Option<usize>,
    /// Texture whose colour multiplies [`Self::diffuse_transmission_color`].
    pub diffuse_transmission_color_texture_index: Option<usize>,

    /// Strength of the normal texture.
    pub normal_scale: f32,

    /// Strength of the occlusion texture.
    pub occlusion_strength: f32,
    /// Whether the back of the surface is visible, too.
    pub double_sided: bool,
    /// Whether the reflections of the screen leave the surface out: `"screen_reflections"` is
    /// `false` in the `extras` of the material (REQ-RND-175).
    pub skip_screen_reflections: bool,

    /// How alpha is used.
    pub alpha_mode: AlphaMode,

    /// Index of the base color texture, if any.
    pub base_color_texture_index: Option<usize>,

    /// Index of the metallic-roughness texture, if any.
    pub metallic_roughness_texture_index: Option<usize>,

    /// Index of the normal texture, if any.
    pub normal_texture_index: Option<usize>,

    /// Index of the occlusion texture, if any.
    pub occlusion_texture_index: Option<usize>,

    /// Index of the emissive texture, if any.
    pub emissive_texture_index: Option<usize>,

    /// Where each texture lies on the mesh, by its [`TextureSlot`](super::TextureSlot): the
    /// set of texture coordinates and the transform of `KHR_texture_transform`
    /// (REQ-ASSET-044). Read it with [`Self::placement`].
    pub placements: [super::TexturePlacement; 8],

    /// Layers of ground that are drawn near the camera in place of the baked maps, if any
    /// (REQ-RND-167).
    pub layers: Option<super::GroundLayers>,
}

impl Default for ModelMaterial {
    fn default() -> Self {
        Self {
            name: None,
            base_color: [1.0, 1.0, 1.0, 1.0],
            metallic: 1.0,
            roughness: 1.0,
            emissive: [0.0, 0.0, 0.0],
            emissive_strength: 1.0,
            transmission: 0.0,
            transmission_texture_index: None,
            clearcoat: 0.0,
            clearcoat_roughness: 0.0,
            clearcoat_texture_index: None,
            diffuse_transmission: 0.0,
            diffuse_transmission_color: [1.0, 1.0, 1.0],
            diffuse_transmission_texture_index: None,
            diffuse_transmission_color_texture_index: None,
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            double_sided: false,
            skip_screen_reflections: false,
            alpha_mode: AlphaMode::Opaque,
            base_color_texture_index: None,
            metallic_roughness_texture_index: None,
            normal_texture_index: None,
            occlusion_texture_index: None,
            emissive_texture_index: None,
            placements: [super::TexturePlacement::default(); 8],
            layers: None,
        }
    }
}
