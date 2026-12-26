//! The images that the materials of a model use, and how often each is made into a texture.

use std::collections::{BTreeMap, BTreeSet};

use vibe_assets::gpu_texture::TextureContent;
use vibe_assets::{Model as ModelData, ModelMaterial};

use super::material_textures;

/// The roughness texture and the normal map of each material that has both, once each.
pub(super) fn spread_pairs(materials: &[&ModelMaterial]) -> BTreeSet<(usize, usize)> {
    let pair = |material: &&ModelMaterial| {
        Some((
            material.metallic_roughness_texture_index?,
            material.normal_texture_index?,
        ))
    };
    materials.iter().filter_map(pair).collect()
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
    // The roughness of a material with a normal map is made with it, see `spread_pairs`.
    let plain = |material: &&&ModelMaterial| {
        let has_normals = material.normal_texture_index.is_some();
        material_textures(material)
            .into_iter()
            .filter(move |(_, content)| {
                !has_normals || *content != TextureContent::MetallicRoughness
            })
    };
    for (index, content) in materials.iter().flat_map(|m| plain(&m)) {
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
