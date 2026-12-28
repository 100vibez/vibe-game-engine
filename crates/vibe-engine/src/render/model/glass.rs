//! Pair the two pictures sharing the emission slot (ADR-0154).
use super::{
    texture_name, waits_for, Copies, Model, ModelData, ModelMaterial, Stores, TextureContent,
    TextureId, Textures,
};
use std::sync::Arc;
use vibe_assets::TextureSlot;

impl Model {
    pub(super) fn glass_id(
        &self,
        stores: Stores<'_>,
        scene: &ModelData,
        material: &ModelMaterial,
    ) -> Option<(usize, TextureId)> {
        if material.transmission == 0.0 {
            return None;
        }
        let index = material.applied_texture(TextureSlot::Transmission)?;
        let image = scene.textures.get(index)?.image_index;
        let map = self.texture_id(stores, scene, index, image).picture()?;
        let glow = material.emissive_texture_index.and_then(|i| {
            self.texture_id(stores, scene, i, scene.textures.get(i)?.image_index)
                .picture()
        });
        Some((image, TextureId::Glass(map, glow)))
    }

    pub(super) fn ask_for_glass(
        &self,
        stores: Stores<'_>,
        scene: &Arc<ModelData>,
        material: &ModelMaterial,
        textures: &mut Textures,
        copies: &mut Copies,
    ) -> bool {
        let Some((image, id)) = self.glass_id(stores, scene, material) else {
            return false;
        };
        let mut waits = false;
        let mut picture = |i| self.source(stores, scene, i, copies, &mut waits);
        let Some(map) = material
            .applied_texture(TextureSlot::Transmission)
            .and_then(&mut picture)
        else {
            return waits;
        };
        let glow = material.emissive_texture_index.and_then(picture);
        if waits {
            return true;
        }
        let name = texture_name(&self.file, image);
        textures.request_glass(&mut copies.makers, (id, &name), map, glow);
        waits_for(textures, copies, id, &[TextureContent::Color])
    }
}
