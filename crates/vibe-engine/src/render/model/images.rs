//! The images that the materials of a model use, and how often each is made into a texture.

use std::collections::{BTreeMap, BTreeSet};

use vibe_assets::gpu_texture::TextureContent;
use vibe_assets::{Model as ModelData, ModelMaterial, TextureSlot};

use super::cutout::cut_texture;
use super::through;

/// The textures of a material that are applied, and what they hold.
pub(super) fn material_textures(material: &ModelMaterial) -> [(Option<usize>, TextureContent); 5] {
    let of = |slot| material.applied_texture(slot);
    let glow = if through::is_thin(material) {
        TextureSlot::DiffuseTransmission
    } else {
        TextureSlot::Emissive
    };
    [
        (of(TextureSlot::BaseColor), TextureContent::Color),
        (
            of(TextureSlot::MetallicRoughness),
            TextureContent::MetallicRoughness,
        ),
        (of(TextureSlot::Normal), TextureContent::Normal),
        // The picture of the light that a thin material passes is in the slot of the emission.
        (of(glow), TextureContent::Color),
        (of(TextureSlot::Occlusion), TextureContent::Occlusion),
    ]
}

/// The roughness texture and the normal map of each material that has both, once each.
pub(super) fn spread_pairs(materials: &[&ModelMaterial]) -> BTreeSet<(usize, usize)> {
    let pair = |material: &&ModelMaterial| {
        Some((
            material.applied_texture(TextureSlot::MetallicRoughness)?,
            spread_normals(material)?,
        ))
    };
    materials.iter().filter_map(pair).collect()
}

/// The normal map of a material whose spread goes into its roughness (ADR-0098). The two
/// maps lie on the mesh in the same way, or the spread of one place would roughen another
/// (REQ-ASSET-044).
pub(super) fn spread_normals(material: &ModelMaterial) -> Option<usize> {
    let [roughness, normals] = [TextureSlot::MetallicRoughness, TextureSlot::Normal];
    let together = material.placement(roughness) == material.placement(normals);
    material.applied_texture(normals).filter(|_| together)
}

/// An image that has to be loaded.
pub(super) struct ImageUse {
    /// A texture that shows the image.
    pub texture: usize,
    /// What the image is used for. It becomes a texture for each.
    pub contents: BTreeSet<TextureContent>,
}

/// Collects the images that materials use, by their index in the file.
pub(super) fn used_images(
    scene: &ModelData,
    materials: &[&ModelMaterial],
) -> BTreeMap<usize, ImageUse> {
    let mut images = BTreeMap::new();
    // The roughness of a material with a normal map is made with it, see `spread_pairs`,
    // and the colour of a material with a cutoff for that cutoff, see `cut_texture`.
    let plain = |material: &&&ModelMaterial| {
        let has_normals = spread_normals(material).is_some();
        let cut = cut_texture(material).map(|(texture, _)| texture);
        let colour = material.applied_texture(TextureSlot::BaseColor);
        let is_cut = move |slot: usize| slot == 0 && cut.is_some() && cut == colour;
        let textures = material_textures(material).into_iter().enumerate();
        textures
            .filter(move |(slot, (_, content))| {
                !is_cut(*slot) && (!has_normals || *content != TextureContent::MetallicRoughness)
            })
            .map(|(_, texture)| texture)
    };
    let of_ground = materials.iter().flat_map(|m| super::ground::textures_of(m));
    let of_ground = of_ground.map(|(index, content)| (Some(index), content));
    for (index, content) in materials.iter().flat_map(|m| plain(&m)).chain(of_ground) {
        let Some((index, texture)) = index.and_then(|i| Some((i, scene.textures.get(i)?))) else {
            continue;
        };
        images
            .entry(texture.image_index)
            .or_insert_with(|| ImageUse {
                texture: index,
                contents: BTreeSet::new(),
            })
            .contents
            .insert(content);
    }
    images
}
