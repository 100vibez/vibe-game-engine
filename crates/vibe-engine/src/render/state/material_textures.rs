//! The textures of a material, bound for the passes that draw it.

use std::sync::Arc;

use vibe_assets::gpu_texture::TextureContent;
use vibe_assets::AssetId;
use vibe_renderer::{create_material_texture_bind_group, Material};

use super::RenderState;
use crate::asset_loading::{Found, Named, Stores};
use crate::render::copies::BoundTextures;
use crate::render::textures::{
    MaterialTextures, Picture, PictureSource, TextureId, MATERIAL_CONTENTS,
};

impl RenderState {
    /// Asks the threads for the textures of a material that are pictures in files of their
    /// own, from the pictures in the store. Returns whether a texture is not there yet.
    pub(super) fn make_textures(
        &mut self,
        material: &Material,
        textures: &MaterialTextures,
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
        let textures_of = textures.iter().copied().zip(MATERIAL_CONTENTS);
        for ((id, content), path) in textures_of.zip(paths) {
            let name = path.as_deref().unwrap_or("texture");
            waits |= match id {
                Some(TextureId::File(asset)) => {
                    self.ask_for_texture((TextureId::File(asset), name), content, stores, asset)
                }
                Some(id @ TextureId::Spread(Picture::File(roughness), Picture::File(normals))) => {
                    self.ask_for_spread((id, name), [roughness, normals], stores)
                }
                _ => false,
            };
        }
        waits
    }

    /// Asks the threads for the roughness of a material with the spread of its normal map,
    /// if both pictures are loaded. Returns whether the texture is not there yet and can still
    /// come.
    fn ask_for_spread(
        &mut self,
        (id, name): (TextureId, &str),
        files: [AssetId; 2],
        stores: Stores<'_>,
    ) -> bool {
        let mut sources = [None, None];
        for (source, file) in sources.iter_mut().zip(files) {
            match stores.image(file) {
                Found::Loaded(image) => *source = Some(PictureSource::File(image.clone())),
                Found::Waiting => {
                    self.copies.waits.for_asset(Named::Image(file));
                    return true;
                }
                Found::Failed => return false,
            }
        }
        let [Some(roughness), Some(normals)] = sources else {
            return false;
        };
        let makers = &mut self.copies.makers;
        self.textures
            .request_spread(makers, (id, name), roughness, normals);
        self.wait_for(id, TextureContent::MetallicRoughness)
    }

    /// Whether a texture is being made, and the frame waits for it.
    fn wait_for(&mut self, id: TextureId, content: TextureContent) -> bool {
        if !self.textures.is_making(id, content) {
            return false;
        }
        self.copies.waits.for_copy();
        true
    }

    /// Asks the threads for one texture of a picture, if the picture is loaded. Returns
    /// whether the texture is not there yet and can still come.
    fn ask_for_texture(
        &mut self,
        (id, name): (TextureId, &str),
        content: TextureContent,
        stores: Stores<'_>,
        asset: AssetId,
    ) -> bool {
        let image = match stores.image(asset) {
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
        self.wait_for(id, content)
    }

    /// Gets or creates the bind group of a material. `textures` says which textures it shows.
    /// One in a file of its own is asked for on first use, and is the default texture until it
    /// is made.
    ///
    /// Returns the bind group if the material has any textures specified, with what a shader
    /// must know of the textures in it, or `None` if the material uses only default textures
    /// (no custom textures).
    pub(super) fn get_or_create_material_bind_group(
        &mut self,
        material: &Material,
        textures: &MaterialTextures,
        stores: Stores<'_>,
    ) -> Option<BoundTextures> {
        if textures.iter().all(Option::is_none) {
            return None;
        }
        let kept = self.material_bind_group_cache.get(textures);
        if let Some(bound) = kept.or_else(|| self.copies.bind_groups.get(textures)) {
            return Some(bound.clone());
        }

        let waits = self.make_textures(material, textures, stores);
        let textures_of = textures.iter().copied().zip(MATERIAL_CONTENTS);

        // Textures that are not set or failed to load use the fallback.
        let mut views = self.default_textures.material_views();
        let slots = [
            &mut views.base_color,
            &mut views.metallic_roughness,
            &mut views.normal,
            &mut views.emissive,
            &mut views.occlusion,
        ];
        // The default normal map holds numbers from 0 to 1.
        let mut normal_has_sign = false;
        for (slot, (id, content)) in slots.into_iter().zip(textures_of) {
            let Some((id, texture)) =
                id.and_then(|id| Some((id, self.textures.sampled(id, content)?)))
            else {
                continue;
            };
            *slot = texture;
            normal_has_sign |=
                content == TextureContent::Normal && self.textures.normal_has_sign(id);
        }

        let group = Arc::new(create_material_texture_bind_group(
            &self.context.device,
            &self.material_bind_group_layout,
            &views,
            "Entity Material Bind Group",
        ));
        let bound = BoundTextures {
            group,
            normal_has_sign,
        };
        let cache = if waits {
            &mut self.copies.bind_groups
        } else {
            &mut self.material_bind_group_cache
        };
        cache.insert(*textures, bound.clone());
        Some(bound)
    }
}
