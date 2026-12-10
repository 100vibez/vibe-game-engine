//! The textures of a material, bound for the passes that draw it.

use std::sync::Arc;

use vibe_renderer::{create_material_texture_bind_group, Material};

use super::RenderState;
use crate::asset_loading::{Found, Stores};
use crate::render::textures::{MaterialTextures, TextureId, MATERIAL_CONTENTS};

impl RenderState {
    /// Makes the textures of a material that are pictures in files of their own, from the
    /// pictures in the store. Returns whether a picture is not loaded yet.
    fn make_textures(
        &mut self,
        material: &Material,
        textures: MaterialTextures,
        stores: Stores<'_>,
    ) -> bool {
        let paths = [
            &material.base_color_texture,
            &material.metallic_roughness_texture,
            &material.normal_texture,
            &material.emissive_texture,
            &material.ao_texture,
        ];
        let mut waits = false;
        let textures_of = textures.into_iter().zip(MATERIAL_CONTENTS);
        for ((id, content), path) in textures_of.zip(paths) {
            let Some(id @ TextureId::File(asset)) = id else {
                continue;
            };
            let name = path.as_deref().unwrap_or("texture");
            match stores.image(asset) {
                Found::Loaded(image) => self.textures.load(id, name, content, image.bytes()),
                Found::Waiting => waits = true,
                Found::Failed => {}
            }
        }
        waits
    }

    /// Gets or creates the bind group of a material. `textures` says which textures it shows.
    /// One in a file of its own is made on first use, from the picture in the store.
    ///
    /// Returns `Some(Arc<BindGroup>)` if the material has any textures specified,
    /// or `None` if the material uses only default textures (no custom textures).
    pub(super) fn get_or_create_material_bind_group(
        &mut self,
        material: &Material,
        textures: MaterialTextures,
        stores: Stores<'_>,
    ) -> Option<Arc<wgpu::BindGroup>> {
        if textures.iter().all(Option::is_none) {
            return None;
        }
        if let Some(bind_group) = self.material_bind_group_cache.get(&textures) {
            return Some(Arc::clone(bind_group));
        }

        let waits = self.make_textures(material, textures, stores);
        let textures_of = textures.into_iter().zip(MATERIAL_CONTENTS);

        // Textures that are not set or failed to load use the fallback.
        let mut views = self.default_textures.material_views();
        let slots = [
            &mut views.base_color,
            &mut views.metallic_roughness,
            &mut views.normal,
            &mut views.emissive,
            &mut views.occlusion,
        ];
        for (slot, (id, content)) in slots.into_iter().zip(textures_of) {
            let view = id.and_then(|id| self.textures.view(id, content));
            *slot = view.unwrap_or(slot);
        }

        let bind_group = Arc::new(create_material_texture_bind_group(
            &self.context.device,
            &self.material_bind_group_layout,
            &views,
            &self.default_textures.sampler,
            "Entity Material Bind Group",
        ));
        if waits {
            self.objects_wait = true;
        } else {
            self.material_bind_group_cache
                .insert(textures, Arc::clone(&bind_group));
        }
        Some(bind_group)
    }
}
