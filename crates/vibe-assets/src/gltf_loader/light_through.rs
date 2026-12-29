//! The light that a thin surface passes to its far side, as a file of glTF gives it with
//! `KHR_materials_diffuse_transmission` (REQ-RND-154).

use gltf::json::Value;

use super::materials::{is_carried, placement, InFile, Transform, TRANSFORM};
use crate::model::{ModelMaterial, TextureSlot};

/// The name of the extension.
pub(super) const EXTENSION: &str = "KHR_materials_diffuse_transmission";

/// Adds what the extension of `file` says to `read`, the material read so far.
///
/// The renderer keeps the light that passes where it keeps the light that a surface sends
/// out, and where clear glass keeps its own share. A material with an emission, or one of
/// clear glass, therefore keeps that and loses the light through it, and the log says so.
/// Of the two textures of the extension a material keeps both when they are one texture
/// that lies in one way, and the one of the colour otherwise.
pub(super) fn read(
    mut read: ModelMaterial,
    material: &gltf::Material,
    file: &gltf::json::Material,
) -> ModelMaterial {
    let extension = file.extensions.as_ref();
    let Some(extension) = extension.and_then(|e| e.others.get(EXTENSION)) else {
        return read;
    };
    let name = material.name().unwrap_or("unnamed");
    let factor = number(extension, "diffuseTransmissionFactor").unwrap_or(0.0);
    if factor <= 0.0 {
        return read;
    }
    if let Some(kept) = kept_instead(&read) {
        log::warn!(
            "Material '{name}' passes light to its far side and is {kept} as well. A \
             material has one of the two: the light through it is left out"
        );
        return read;
    }
    let slot = TextureSlot::DiffuseTransmission;
    let (colour, share) = textures(extension, material);
    read.diffuse_transmission = factor.min(1.0);
    read.diffuse_transmission_color = colour_factor(extension);
    read.diffuse_transmission_color_texture_index = colour.map(|(index, _)| index);
    read.diffuse_transmission_texture_index = share.map(|(index, _)| index);
    if let Some((_, placement)) = colour.or(share) {
        read.placements[slot as usize] = placement;
    }
    // Without an emission the texture of one is not read, and its slot is the one above.
    read.emissive_texture_index = None;
    read
}

/// Takes away the textures of the extension that the file does not have. The library checks
/// the references that it knows, and not these.
pub(super) fn keep_known_textures(material: &mut ModelMaterial, known: impl Fn(&usize) -> bool) {
    let colour = &mut material.diffuse_transmission_color_texture_index;
    *colour = colour.filter(&known);
    let share = &mut material.diffuse_transmission_texture_index;
    *share = share.filter(&known);
}

/// What a material is that cannot pass light to its far side as well, since the renderer
/// keeps both in one place.
fn kept_instead(read: &ModelMaterial) -> Option<&'static str> {
    let glows = read.emissive_strength > 0.0 && read.emissive.iter().any(|part| *part > 0.0);
    if read.transmission > 0.0 {
        Some("clear glass")
    } else if glows {
        Some("an emission")
    } else {
        None
    }
}

/// The texture of the colour and that of the factor, each if a mesh carries it. A material
/// has one picture for both: a texture of the factor that is another one, or lies otherwise,
/// is left out.
fn textures(extension: &Value, material: &gltf::Material) -> (Option<InFile>, Option<InFile>) {
    let slot = TextureSlot::DiffuseTransmission;
    let texture = |key: &str| -> Option<InFile> {
        let info = extension.get(key)?;
        let index = usize::try_from(info.get("index")?.as_u64()?).ok()?;
        let coordinates = info.get("texCoord").and_then(Value::as_u64).unwrap_or(0);
        let transform = Transform::among(info.get("extensions").and_then(|e| e.get(TRANSFORM)));
        // A set whose number does not fit is one that no mesh has.
        let at = placement(u32::try_from(coordinates).unwrap_or(u32::MAX), transform);
        is_carried(material, slot, at.coordinates).then_some((index, at))
    };
    let colour = texture("diffuseTransmissionColorTexture");
    let share = texture("diffuseTransmissionTexture");
    if colour.is_some() && share.is_some() && colour != share {
        log::warn!(
            "The texture of the diffuse transmission of material '{}' is not the one of its \
             colour, lying as that one does. The two are read as one picture: the texture \
             of the factor is left out",
            material.name().unwrap_or("unnamed")
        );
        return (colour, None);
    }
    (colour, share)
}

fn number(extension: &Value, key: &str) -> Option<f32> {
    extension.get(key)?.as_f64().map(|value| value as f32)
}

/// The colour of the light that passes: white when the file names none.
fn colour_factor(extension: &Value) -> [f32; 3] {
    let values = extension
        .get("diffuseTransmissionColorFactor")
        .and_then(Value::as_array);
    let at = |i: usize| values.and_then(|v| v.get(i)?.as_f64()).map(|v| v as f32);
    [0, 1, 2].map(|i| at(i).unwrap_or(1.0).clamp(0.0, 1.0))
}
