//! The sprites, which a pass of the render graph draws.

use vibe_assets::gpu_texture::TextureContent;
use vibe_renderer::{Bloom, SpriteFrame};

use super::super::extraction::{ExtractedSceneData, ExtractedSprites};
use super::RenderState;
use crate::asset_loading::{Found, Stores};
use crate::render::sprites::{PictureNow, PictureTexture};
use crate::render::textures::{PictureSource, TextureId};

/// What the textures of sprites hold. They are blended, and the colours below transparent
/// pixels must not show at the edges.
const CONTENT: TextureContent = TextureContent::PremultipliedColor;

impl RenderState {
    /// Asks the threads for the textures of the pictures that sprites show, if the pictures
    /// are loaded.
    pub(super) fn ask_for_sprite_pictures(
        &mut self,
        sprites: &ExtractedSprites,
        stores: Stores<'_>,
    ) {
        // First, so that a picture whose texture is out of date is asked for in this frame.
        self.free_copies(stores);
        for picture in &sprites.pictures {
            let id = TextureId::File(picture.id);
            // A texture of data that the picture had before is drawn until the new one is
            // there (REQ-ASSET-030).
            let is_there = self.textures.knows(id, CONTENT) && !self.textures.is_stale(id, CONTENT);
            if is_there || self.textures.is_making(id, CONTENT) {
                continue;
            }
            if let Found::Loaded(image) = stores.image(picture.id) {
                let source = PictureSource::File(image.clone());
                let makers = &mut self.copies.makers;
                self.textures
                    .request(makers, (id, &picture.file), &[CONTENT], source);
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
