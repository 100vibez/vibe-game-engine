//! Materials and textures of GLTF files.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use super::GltfError;
use crate::texture::{Texture, TextureError, TextureLoader};
use crate::AssetReader;

/// A texture embedded in or referenced by a GLTF file.
#[derive(Debug, Clone, Default)]
pub struct GltfTexture {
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

impl GltfTexture {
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
pub enum GltfAlphaMode {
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

/// Material properties from a GLTF file.
///
/// Texture indices point into [`GltfScene::textures`](super::GltfScene::textures).
#[derive(Debug, Clone)]
pub struct GltfMaterial {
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

    /// The factor of the extension `KHR_materials_emissive_strength`, which multiplies
    /// [`Self::emissive`] and has no unit. 1 without the extension. The unit of the product is
    /// [`GltfScene::emissive_luminance`](super::GltfScene::emissive_luminance) (REQ-RND-059).
    pub emissive_strength: f32,

    /// Fraction of light entering the surface that passes through it (REQ-RND-081).
    pub transmission: f32,
    /// Texture whose linear red channel multiplies the transmission factor.
    pub transmission_texture_index: Option<usize>,

    /// Strength of the normal texture.
    pub normal_scale: f32,

    /// Strength of the occlusion texture.
    pub occlusion_strength: f32,
    /// Whether the back of the surface is visible, too.
    pub double_sided: bool,

    /// How alpha is used.
    pub alpha_mode: GltfAlphaMode,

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
}

impl Default for GltfMaterial {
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
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            double_sided: false,
            alpha_mode: GltfAlphaMode::Opaque,
            base_color_texture_index: None,
            metallic_roughness_texture_index: None,
            normal_texture_index: None,
            occlusion_texture_index: None,
            emissive_texture_index: None,
        }
    }
}

// Meshes have one set of texture coordinates.
fn usable(
    material: &gltf::Material,
    slot: &str,
    texture: gltf::Texture,
    coordinates: u32,
) -> Option<usize> {
    if coordinates == 0 {
        return Some(texture.index());
    }
    log::warn!(
        "The {slot} texture of material '{}' uses texture coordinates {coordinates}, \
             which are not supported, and is left out",
        material.name().unwrap_or("unnamed")
    );
    None
}

/// Parses a GLTF material into our material structure.
pub(super) fn parse_material(material: &gltf::Material) -> GltfMaterial {
    let pbr = material.pbr_metallic_roughness();
    let normal = material.normal_texture();
    let occlusion = material.occlusion_texture();

    let glass = material.transmission();
    GltfMaterial {
        transmission: glass
            .as_ref()
            .map_or(0.0, gltf::material::Transmission::transmission_factor),
        transmission_texture_index: glass
            .and_then(|t| t.transmission_texture())
            .and_then(|info| usable(material, "transmission", info.texture(), info.tex_coord())),
        name: material.name().map(String::from),
        base_color: pbr.base_color_factor(),
        metallic: pbr.metallic_factor(),
        roughness: pbr.roughness_factor(),
        emissive: material.emissive_factor(),
        emissive_strength: material.emissive_strength().unwrap_or(1.0),
        normal_scale: normal
            .as_ref()
            .map_or(1.0, gltf::material::NormalTexture::scale),
        double_sided: material.double_sided(),
        occlusion_strength: occlusion
            .as_ref()
            .map_or(1.0, gltf::material::OcclusionTexture::strength),
        alpha_mode: match material.alpha_mode() {
            gltf::material::AlphaMode::Opaque => GltfAlphaMode::Opaque,
            gltf::material::AlphaMode::Mask => GltfAlphaMode::Mask {
                cutoff: material.alpha_cutoff().unwrap_or(0.5),
            },
            gltf::material::AlphaMode::Blend => GltfAlphaMode::Blend,
        },
        base_color_texture_index: pbr
            .base_color_texture()
            .and_then(|info| usable(material, "base colour", info.texture(), info.tex_coord())),
        metallic_roughness_texture_index: pbr.metallic_roughness_texture().and_then(|info| {
            usable(
                material,
                "metallic-roughness",
                info.texture(),
                info.tex_coord(),
            )
        }),
        normal_texture_index: normal
            .and_then(|info| usable(material, "normal", info.texture(), info.tex_coord())),
        occlusion_texture_index: occlusion
            .and_then(|info| usable(material, "occlusion", info.texture(), info.tex_coord())),
        emissive_texture_index: material
            .emissive_texture()
            .and_then(|info| usable(material, "emissive", info.texture(), info.tex_coord())),
    }
}

/// The luminance in cd/m² of an emissive value of 1 in the files of glTF 2.0
/// (the specification, "Materials", "Emissive Parameter").
pub const GLTF_EMISSIVE_LUMINANCE: f32 = 1.0;

/// The luminance in cd/m² of an emissive value of 1 in the files of the glTF exporter of
/// Blender. It writes the strength of emission of Blender, a radiance in its watts, without
/// converting it, and converts the watts of its lights with 683 lm/W (ADR-0040, section 5).
pub const BLENDER_EMISSIVE_LUMINANCE: f32 = 683.0;

/// The luminance in cd/m² of an emissive value of 1 in a file written by `generator`, the
/// program that the file names in `asset.generator` (REQ-RND-059).
#[must_use]
pub fn emissive_luminance(generator: Option<&str>) -> f32 {
    match generator {
        Some(name) if name.starts_with("Khronos glTF Blender I/O") => BLENDER_EMISSIVE_LUMINANCE,
        _ => GLTF_EMISSIVE_LUMINANCE,
    }
}

/// Finds the image of a GLTF texture.
///
/// Images in separate files are looked up in `folder` and read later. An image
/// that cannot be found gives a texture without data, so that the textures
/// after it keep their indices.
pub(super) fn parse_texture(
    texture: &gltf::Texture,
    buffer_data: &[gltf::buffer::Data],
    folder: Option<&Path>,
) -> GltfTexture {
    let image = texture.source();
    let mut result = GltfTexture {
        name: image.name().map(String::from),
        image_index: image.index(),
        ..Default::default()
    };
    match image.source() {
        gltf::image::Source::View { view, mime_type } => {
            result.mime_type = Some(mime_type.to_string());
            result.data = buffer_data
                .get(view.buffer().index())
                .and_then(|buffer| buffer.0.get(view.offset()..view.offset() + view.length()))
                .map(<[u8]>::to_vec)
                .unwrap_or_default();
        }
        gltf::image::Source::Uri { uri, mime_type } => {
            result.mime_type = mime_type.map(String::from);
            if let Some(data_uri) = uri.strip_prefix("data:") {
                if let Some((mime_type, data)) = parse_data_uri(data_uri) {
                    result.mime_type = mime_type.or(result.mime_type);
                    result.data = data;
                }
            } else {
                let name = urlencoding::decode(uri).unwrap_or_else(|_| uri.into());
                result.path = folder.map(|folder| folder.join(name.as_ref()));
            }
        }
    }
    result
}

/// Splits `[<mime-type>][;base64],<data>` into the type and the decoded data.
pub(super) fn parse_data_uri(uri: &str) -> Option<(Option<String>, Vec<u8>)> {
    let (header, data) = uri.split_once(',')?;
    let data = if header.contains("base64") {
        base64_decode(data).ok()?
    } else {
        urlencoding::decode(data).ok()?.into_owned().into_bytes()
    };
    let mime_type = header.split(';').next().filter(|mime| !mime.is_empty());
    Some((mime_type.map(String::from), data))
}

/// Simple base64 decoder (basic implementation).
#[allow(clippy::cast_possible_truncation)]
pub(super) fn base64_decode(input: &str) -> Result<Vec<u8>, GltfError> {
    const BASE64_CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let input = input.trim();
    let mut result = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0;

    for ch in input.chars() {
        if ch == '=' {
            break;
        }

        let value = BASE64_CHARS
            .find(ch)
            .ok_or_else(|| GltfError::ParseError("Invalid base64 character".to_string()))?
            as u32;

        buffer = (buffer << 6) | value;
        bits += 6;

        if bits >= 8 {
            bits -= 8;
            result.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }

    Ok(result)
}
