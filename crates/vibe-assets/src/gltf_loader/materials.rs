//! Materials and textures of GLTF files.

use std::path::Path;

use crate::model::{
    AlphaMode, ModelError, ModelMaterial, ModelTexture, TexturePlacement, TextureSlot,
};

/// The name of the extension of glTF that places a texture.
pub(super) const TRANSFORM: &str = "KHR_texture_transform";

/// The transform of a texture in a file (`KHR_texture_transform`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Transform {
    offset: [f32; 2],
    rotation: f32,
    scale: [f32; 2],
    /// The set of coordinates, when the transform names one in place of that of the texture.
    coordinates: Option<u32>,
}

impl Transform {
    /// The transform of a base colour, metallic-roughness, emissive or transmission texture.
    fn of(info: &gltf::texture::Info) -> Option<Self> {
        info.texture_transform().map(|transform| Self {
            offset: transform.offset(),
            rotation: transform.rotation(),
            scale: transform.scale(),
            coordinates: transform.tex_coord(),
        })
    }

    /// The transform among the extensions of a normal, an occlusion or a clear coat texture,
    /// which the glTF library keeps as it read them.
    pub(super) fn among(transform: Option<&gltf::json::Value>) -> Option<Self> {
        let transform = transform?;
        let pair = |name: &str, or: f32| {
            let values = transform.get(name).and_then(gltf::json::Value::as_array);
            let at = |i: usize| values.and_then(|v| v.get(i)?.as_f64()).map(|v| v as f32);
            [at(0).unwrap_or(or), at(1).unwrap_or(or)]
        };
        let number = |name: &str| transform.get(name).and_then(gltf::json::Value::as_f64);
        Some(Self {
            offset: pair("offset", 0.0),
            rotation: number("rotation").unwrap_or(0.0) as f32,
            scale: pair("scale", 1.0),
            coordinates: transform
                .get("texCoord")
                .map(|set| set.as_u64().and_then(|set| u32::try_from(set).ok()))
                // A set that is no number is one that no mesh has.
                .map(|set| set.unwrap_or(u32::MAX)),
        })
    }
}

/// A texture as a file has it for a slot: its index, and where it lies on the mesh.
pub(super) type InFile = (usize, TexturePlacement);

/// Where a texture on the set `coordinates` lies with its transform, which may name another set.
pub(super) fn placement(coordinates: u32, transform: Option<Transform>) -> TexturePlacement {
    let plain = TexturePlacement {
        coordinates,
        ..Default::default()
    };
    transform.map_or(plain, |transform| TexturePlacement {
        coordinates: transform.coordinates.unwrap_or(coordinates),
        offset: transform.offset,
        rotation: transform.rotation,
        scale: transform.scale,
    })
}

/// The textures of a material as the file has them, for each slot.
fn in_file(
    material: &gltf::Material,
    file: &gltf::json::Material,
    coat: Option<InFile>,
) -> [Option<InFile>; 7] {
    let info = |info: gltf::texture::Info| {
        let placement = placement(info.tex_coord(), Transform::of(&info));
        (info.texture().index(), placement)
    };
    let pbr = material.pbr_metallic_roughness();
    let extensions_of_normal = file
        .normal_texture
        .as_ref()
        .and_then(|t| t.extensions.as_ref());
    let extensions_of_occlusion = file
        .occlusion_texture
        .as_ref()
        .and_then(|t| t.extensions.as_ref());
    // In the order of `TextureSlot::ALL`.
    [
        pbr.base_color_texture().map(info),
        pbr.metallic_roughness_texture().map(info),
        material.normal_texture().map(|normal| {
            let transform =
                extensions_of_normal.and_then(|e| Transform::among(e.others.get(TRANSFORM)));
            (
                normal.texture().index(),
                placement(normal.tex_coord(), transform),
            )
        }),
        material.occlusion_texture().map(|occlusion| {
            let transform =
                extensions_of_occlusion.and_then(|e| Transform::among(e.others.get(TRANSFORM)));
            (
                occlusion.texture().index(),
                placement(occlusion.tex_coord(), transform),
            )
        }),
        material.emissive_texture().map(info),
        material
            .transmission()
            .and_then(|glass| glass.transmission_texture())
            .map(info),
        coat,
    ]
}

/// Whether a mesh carries the coordinates that the texture of a slot reads: those are the first
/// two sets of a file (REQ-ASSET-044). A texture on a later set is left out.
pub(super) fn is_carried(material: &gltf::Material, slot: TextureSlot, coordinates: u32) -> bool {
    if coordinates > 1 {
        log::warn!(
            "The {} texture of material '{}' uses texture coordinates {coordinates}, \
             which are not supported, and is left out",
            slot.name(),
            material.name().unwrap_or("unnamed")
        );
    }
    coordinates <= 1
}

/// The textures of a material that a mesh carries, by slot, and where each lies. The picture
/// of the light through a thin material has the last place, which its own reader fills.
fn carried(
    material: &gltf::Material,
    file: &gltf::json::Material,
    coat: Option<InFile>,
) -> ([Option<usize>; 7], [TexturePlacement; 8]) {
    let mut indices = [None; 7];
    let mut placements = [TexturePlacement::default(); 8];
    let found = in_file(material, file, coat);
    for (slot, found) in TextureSlot::ALL.into_iter().zip(found) {
        let found = found.filter(|(_, at)| is_carried(material, slot, at.coordinates));
        if let Some((index, placement)) = found {
            indices[slot as usize] = Some(index);
            placements[slot as usize] = placement;
        }
    }
    (indices, placements)
}

/// Parses a GLTF material into our material structure. `file` is the same material as the
/// glTF library read it from the file.
pub(super) fn parse_material(
    material: &gltf::Material,
    file: &gltf::json::Material,
) -> ModelMaterial {
    let pbr = material.pbr_metallic_roughness();
    let normal = material.normal_texture();
    let occlusion = material.occlusion_texture();
    let glass = material.transmission();

    let coat = super::clear_coat::of(material);
    let (indices, placements) = carried(material, file, coat.texture);
    let [base, metal, normal_index, occlusion_index, emissive_index, glass_index, coat_index] =
        indices;

    let read = ModelMaterial {
        transmission: glass
            .as_ref()
            .map_or(0.0, gltf::material::Transmission::transmission_factor),
        transmission_texture_index: glass_index,
        clearcoat: coat.factor,
        clearcoat_roughness: coat.roughness,
        clearcoat_texture_index: coat_index,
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
        skip_screen_reflections: is_left_out(material),
        occlusion_strength: occlusion
            .as_ref()
            .map_or(1.0, gltf::material::OcclusionTexture::strength),
        alpha_mode: alpha_mode(material),
        base_color_texture_index: base,
        metallic_roughness_texture_index: metal,
        normal_texture_index: normal_index,
        occlusion_texture_index: occlusion_index,
        emissive_texture_index: emissive_index,
        placements,
        ..Default::default()
    };
    let read = super::light_through::read(read, material, file);
    warn_about_left_out(&read);
    read
}

/// Whether the `extras` of a material leave it out of the reflections of the screen
/// (REQ-RND-175): `"screen_reflections"` is `false` there. Modelling programs write the
/// properties that an author gives a material there. What is no yes or no is reported.
fn is_left_out(material: &gltf::Material) -> bool {
    let extras = material.extras().as_ref();
    let extras: Option<serde_json::Value> =
        extras.and_then(|extras| serde_json::from_str(extras.get()).ok());
    let Some(says) = extras
        .as_ref()
        .and_then(|extras| extras.get("screen_reflections"))
    else {
        return false;
    };
    if says.as_bool().is_none() {
        let name = material.name().unwrap_or("unnamed");
        log::warn!(
            "The material '{name}' has screen_reflections {says}, which is not true or false"
        );
    }
    says.as_bool() == Some(false)
}

fn alpha_mode(material: &gltf::Material) -> AlphaMode {
    match material.alpha_mode() {
        gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
        gltf::material::AlphaMode::Mask => AlphaMode::Mask {
            cutoff: material.alpha_cutoff().unwrap_or(0.5),
        },
        gltf::material::AlphaMode::Blend => AlphaMode::Blend,
    }
}

/// Names in the log the textures of a material that are not applied (REQ-ASSET-044).
fn warn_about_left_out(material: &ModelMaterial) {
    let name = material.name.as_deref().unwrap_or("unnamed");
    for slot in material.coordinate_streams().left_out {
        if let Some(other) = slot.shares().filter(|_| material.lies_apart(slot)) {
            log::warn!(
                "The {} texture of material '{name}' does not lie on the mesh as its {} \
                 texture does, with which it is one picture: it is left out",
                slot.name(),
                other.name()
            );
            continue;
        }
        log::warn!(
            "The {} texture of material '{name}' lies on the mesh in a third way, and a mesh \
             carries two texture coordinates: it is left out",
            slot.name()
        );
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
