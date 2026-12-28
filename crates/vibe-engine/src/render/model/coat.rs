//! The picture of a clear coat, which shares the slot of the occlusion (ADR-0223).
use std::sync::Arc;

use vibe_assets::TextureSlot;

use super::{
    texture_name, waits_for, Copies, Found, Model, ModelData, ModelMaterial, Stores,
    TextureContent, TextureId, Textures,
};

impl Model {
    /// The texture that holds the occlusion of a material with its clear coat, if the coat has
    /// a picture, and the image of that picture.
    pub(super) fn coat_id(
        &self,
        stores: Stores<'_>,
        scene: &ModelData,
        material: &ModelMaterial,
    ) -> Option<(usize, TextureId)> {
        if material.clearcoat <= 0.0 {
            return None;
        }
        let picture = |texture: usize| {
            let image = scene.textures.get(texture)?.image_index;
            let id = self.texture_id(stores, scene, texture, image);
            Some((image, id.picture()?))
        };
        let (image, coat) = picture(material.applied_texture(TextureSlot::ClearCoat)?)?;
        // A texture is kept while each of its pictures has data. One whose file cannot be read
        // must not be among them, or the model would wait for ever.
        let can_be_read = |texture: &usize| {
            let file = stores.image_of(self.id, scene, *texture);
            !file.is_some_and(|file| matches!(stores.image(file), Found::Failed))
        };
        let occlusion = material
            .applied_texture(TextureSlot::Occlusion)
            .filter(can_be_read);
        let occlusion = occlusion.and_then(picture).map(|(_, picture)| picture);
        Some((image, TextureId::Coat(coat, occlusion)))
    }

    /// Asks the threads for that texture. Returns whether the model waits for it.
    pub(super) fn ask_for_coat(
        &self,
        stores: Stores<'_>,
        scene: &Arc<ModelData>,
        material: &ModelMaterial,
        textures: &mut Textures,
        copies: &mut Copies,
    ) -> bool {
        let Some((image, id)) = self.coat_id(stores, scene, material) else {
            return false;
        };
        let mut waits = false;
        let mut picture = |i| self.source(stores, scene, i, copies, &mut waits);
        let coat = material
            .applied_texture(TextureSlot::ClearCoat)
            .and_then(&mut picture);
        let occlusion = material
            .applied_texture(TextureSlot::Occlusion)
            .and_then(picture);
        let Some(coat) = coat.filter(|_| !waits) else {
            return waits;
        };
        let name = texture_name(&self.file, image);
        textures.request_coat(&mut copies.makers, (id, &name), coat, occlusion);
        waits_for(textures, copies, id, &[TextureContent::Color])
    }
}
