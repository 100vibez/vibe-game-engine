//! The colour picture of a material that cuts holes, made so that it covers the same in the
//! distance (REQ-RND-154).

use std::sync::Arc;

use vibe_assets::gpu_texture::cutoff_byte;
use vibe_assets::{AlphaMode, TextureSlot};

use super::{
    texture_name, waits_for, Copies, Model, ModelData, ModelMaterial, Stores, TextureContent,
    TextureId, Textures,
};

/// The texture of the base colour of a material with a cutoff, and the cutoff that the alpha
/// of the texture has to reach: that of the material over the alpha of its colour factor,
/// which the shaders multiply the texture by. None if the factor lets nothing reach it: then
/// nothing of the material is drawn, whatever the texture.
pub(super) fn cut_texture(material: &ModelMaterial) -> Option<(usize, f32)> {
    let AlphaMode::Mask { cutoff } = material.alpha_mode else {
        return None;
    };
    let cutoff = cutoff / material.base_color[3];
    let reached = cutoff.is_finite() && cutoff <= 1.0;
    let texture = material.applied_texture(TextureSlot::BaseColor)?;
    reached.then_some((texture, cutoff))
}

impl Model {
    /// The image of the colour of a material with a cutoff, and its texture.
    pub(super) fn cutout_id(
        &self,
        stores: Stores<'_>,
        scene: &ModelData,
        material: &ModelMaterial,
    ) -> Option<(usize, TextureId)> {
        let (texture, cutoff) = cut_texture(material)?;
        let image = scene.textures.get(texture)?.image_index;
        let picture = self.texture_id(stores, scene, texture, image).picture()?;
        Some((image, TextureId::Cutout(picture, cutoff_byte(cutoff))))
    }

    /// The name and the texture of the colour of a material with a cutoff, once it is made.
    /// It is a texture of its own, and not the one that other materials show of the picture.
    pub(super) fn cutout(
        &self,
        stores: Stores<'_>,
        scene: &ModelData,
        material: &ModelMaterial,
        textures: &Textures,
    ) -> Option<(String, TextureId)> {
        let (image, id) = self.cutout_id(stores, scene, material)?;
        textures.view(id, TextureContent::Color)?;
        Some((texture_name(&self.file, image), id))
    }

    /// Asks the threads for the colour texture of a material with a cutoff. Returns whether
    /// the model waits for it.
    pub(super) fn ask_for_cutout(
        &self,
        stores: Stores<'_>,
        scene: &Arc<ModelData>,
        material: &ModelMaterial,
        textures: &mut Textures,
        copies: &mut Copies,
    ) -> bool {
        let Some((image, id)) = self.cutout_id(stores, scene, material) else {
            return false;
        };
        let Some((texture, cutoff)) = cut_texture(material) else {
            return false;
        };
        let mut waits = false;
        let Some(picture) = self.source(stores, scene, texture, copies, &mut waits) else {
            return waits;
        };
        let name = texture_name(&self.file, image);
        textures.request_cutout(&mut copies.makers, (id, &name), picture, cutoff);
        waits_for(textures, copies, id, &[TextureContent::Color])
    }
}
