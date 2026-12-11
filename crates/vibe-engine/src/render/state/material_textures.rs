//! The textures of a material, bound for the passes that draw it.

use std::sync::Arc;

use vibe_assets::gpu_texture::TextureContent;
use vibe_assets::{AssetId, EncodedImage};
use vibe_renderer::{create_material_texture_bind_group, Material};

use super::RenderState;
use crate::asset_loading::{Found, Named, Stores};
use crate::render::textures::{MaterialTextures, PictureSource, TextureId, MATERIAL_CONTENTS};

impl RenderState {
    /// Asks the threads for the textures of a material that are pictures in files of their
    /// own, from the pictures in the store. Returns whether a texture is not there yet.
    pub(super) fn make_textures(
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
            waits |= self.ask_for_texture((id, name), content, stores.image(asset), asset);
        }
        waits
    }

    /// Asks the threads for one texture of a picture, if the picture is loaded. Returns
    /// whether the texture is not there yet and can still come.
    fn ask_for_texture(
        &mut self,
        (id, name): (TextureId, &str),
        content: TextureContent,
        picture: Found<&EncodedImage>,
        asset: AssetId,
    ) -> bool {
        let image = match picture {
            Found::Loaded(image) => image,
            Found::Waiting => {
                self.copies.waits.for_asset(Named::Image(asset));
                return true;
            }
            Found::Failed => return false,
        };
        let source = PictureSource::File(image.clone());
        let makers = &mut self.copies.makers;
        self.textures
            .request(makers, (id, name), &[content], source);
        if !self.textures.is_making(id, content) {
            return false;
        }
        self.copies.waits.for_copy();
        true
    }

    /// Gets or creates the bind group of a material. `textures` says which textures it shows.
    /// One in a file of its own is asked for on first use, and is the default texture until it
    /// is made.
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
        let kept = self.material_bind_group_cache.get(&textures);
        if let Some(bind_group) = kept.or_else(|| self.copies.bind_groups.get(&textures)) {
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
        let cache = if waits {
            &mut self.copies.bind_groups
        } else {
            &mut self.material_bind_group_cache
        };
        cache.insert(textures, Arc::clone(&bind_group));
        Some(bind_group)
    }
}
