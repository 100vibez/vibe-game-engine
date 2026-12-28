//! Materials and textures of GLTF files.

use std::path::Path;

use crate::model::{AlphaMode, ModelError, ModelMaterial, ModelTexture};

// Meshes have one set of texture coordinates.
fn usable(
    material: &gltf::Material,
    slot: &str,
    texture: gltf::Texture,
    coordinates: u32,
) -> Option<usize> {
    usable_index(material, slot, texture.index(), coordinates)
}

fn usable_index(
    material: &gltf::Material,
    slot: &str,
    texture: usize,
    coordinates: u32,
) -> Option<usize> {
    if coordinates == 0 {
        return Some(texture);
    }
    log::warn!(
        "The {slot} texture of material '{}' uses texture coordinates {coordinates}, \
             which are not supported, and is left out",
        material.name().unwrap_or("unnamed")
    );
    None
}

/// Parses a GLTF material into our material structure.
pub(super) fn parse_material(material: &gltf::Material) -> ModelMaterial {
    let pbr = material.pbr_metallic_roughness();
    let normal = material.normal_texture();
    let occlusion = material.occlusion_texture();

    ModelMaterial {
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
            gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
            gltf::material::AlphaMode::Mask => AlphaMode::Mask {
                cutoff: material.alpha_cutoff().unwrap_or(0.5),
            },
            gltf::material::AlphaMode::Blend => AlphaMode::Blend,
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
        ..of_extensions(material)
    }
}

/// What the extensions of glass and of clear coats say of a material, and nothing else.
fn of_extensions(material: &gltf::Material) -> ModelMaterial {
    let glass = material.transmission();
    let coat = super::clear_coat::of(material);
    ModelMaterial {
        transmission: glass
            .as_ref()
            .map_or(0.0, gltf::material::Transmission::transmission_factor),
        transmission_texture_index: glass
            .and_then(|t| t.transmission_texture())
            .and_then(|info| usable(material, "transmission", info.texture(), info.tex_coord())),
        clearcoat: coat.factor,
        clearcoat_roughness: coat.roughness,
        clearcoat_texture_index: coat.texture.and_then(|(texture, coordinates)| {
            usable_index(material, "clear coat", texture, coordinates)
        }),
        ..Default::default()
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
) -> ModelTexture {
    let image = texture.source();
    let mut result = ModelTexture {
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
pub(super) fn base64_decode(input: &str) -> Result<Vec<u8>, ModelError> {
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
            .ok_or_else(|| ModelError::ParseError("Invalid base64 character".to_string()))?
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
