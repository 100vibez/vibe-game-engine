//! The sprites, which a pass of the render graph draws.

use vibe_assets::gpu_texture::TextureContent;
use vibe_renderer::{Bloom, SpriteFrame};

use super::super::extraction::ExtractedSceneData;
use super::RenderState;
use crate::asset_loading::{Found, Stores};
use crate::render::sprites::{PictureNow, PictureTexture};
use crate::render::textures::{PictureSource, TextureId};

/// What the textures of sprites hold. They are blended, and the colours below transparent
/// pixels must not show at the edges.
const CONTENT: TextureContent = TextureContent::PremultipliedColor;

impl RenderState {
    /// Asks the threads for the textures of the pictures that sprites show and for the map of
    /// the water, if the pictures are loaded.
    pub(super) fn ask_for_pictures(&mut self, scene: &ExtractedSceneData, stores: Stores<'_>) {
        // First, so that a picture whose texture is out of date is asked for in this frame.
        self.free_copies(stores);
        let of_sprites = scene.sprites.pictures.iter().map(|shown| (shown, CONTENT));
        let of_water = scene.water_map.iter();
        let of_water = of_water.map(|map| (map, TextureContent::Numbers));
        for (picture, content) in of_sprites.chain(of_water) {
            let id = TextureId::File(picture.id);
            // A texture of data that the picture had before is drawn until the new one is
            // there (REQ-ASSET-030).
            let is_there = self.textures.knows(id, content) && !self.textures.is_stale(id, content);
            if is_there || self.textures.is_making(id, content) {
                continue;
            }
            if let Found::Loaded(image) = stores.image(picture.id) {
                let source = PictureSource::File(image.clone());
                let makers = &mut self.copies.makers;
                self.textures
                    .request(makers, (id, &picture.file), &[content], source);
            }
        }
    }

    /// Puts the sprites and the layers of tile maps of this frame on the GPU. With the first
    /// one, the frame is put together again with the pass that draws them.
    pub(super) fn sprites(
        &mut self,
        data: &ExtractedSceneData,
        stores: Stores<'_>,
    ) -> Option<SpriteFrame> {
        let has_any = !data.sprites.sprites.is_empty() || !data.sprites.layers.is_empty();
        if has_any && self.features.draw_sprites() {
            self.rebuild_pipeline();
        }
        let textures = &self.textures;
        let picture = |file| {
            let id = TextureId::File(file);
            let found = (textures.sampled(id, CONTENT), textures.size(id, CONTENT));
            if let (Some(view), Some(size)) = found {
                let is_nearest = textures.is_nearest(id);
                return PictureNow::There(PictureTexture {
                    view,
                    size,
                    is_nearest,
                });
            }
            let has_failed = matches!(stores.image(file), Found::Failed);
            if has_failed || textures.knows(id, CONTENT) {
                PictureNow::Failed
            } else {
                PictureNow::Waiting
            }
        };
        // The border of bloom is rounded to at most one and a half of the edge of its settings.
        let beside = match self.pipeline_config.bloom {
            Bloom::Glow(settings) => settings.in_scene(data.bloom).edge.clamp(0.0, 50.0) * 0.03,
            Bloom::None => 0.0,
        };
        self.sprites.place(
            (&self.context.device, &self.context.queue),
            (&data.sprites, &data.camera, beside),
            self.graph_pipeline.resources.motion_vectors.is_some(),
            &self.default_textures.material_views().base_color,
            picture,
        )
    }
}

#[cfg(test)]
mod tests;
