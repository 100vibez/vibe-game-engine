//! The sprites, which a pass of the render graph draws.

use vibe_assets::gpu_texture::TextureContent;
use vibe_renderer::SpriteFrame;

use super::super::extraction::{ExtractedSceneData, ExtractedSprites};
use super::RenderState;
use crate::asset_loading::{Found, Stores};
use crate::render::sprites::PictureTexture;
use crate::render::textures::{PictureSource, TextureId};

/// What the textures of sprites hold. They are blended, and the colours below transparent
/// pixels must not show at the edges.
const CONTENT: TextureContent = TextureContent::PremultipliedColor;

impl RenderState {
    /// Asks the threads for the textures of the pictures that sprites show, if the pictures
    /// are loaded. Until a texture is there, its sprites show a white one, as a material does.
    pub(super) fn ask_for_sprite_pictures(
        &mut self,
        sprites: &ExtractedSprites,
        stores: Stores<'_>,
    ) {
        for picture in &sprites.pictures {
            let id = TextureId::File(picture.id);
            if self.textures.knows(id, CONTENT) || self.textures.is_making(id, CONTENT) {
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
    pub(super) fn sprites(&mut self, data: &ExtractedSceneData) -> Option<SpriteFrame> {
        let has_any = !data.sprites.sprites.is_empty() || !data.sprites.layers.is_empty();
        if has_any && self.features.draw_sprites() {
            self.rebuild_pipeline();
        }
        let textures = &self.textures;
        let texture = |id| {
            let id = TextureId::File(id);
            Some(PictureTexture {
                view: textures.sampled(id, CONTENT)?,
                size: textures.size(id, CONTENT)?,
                is_nearest: textures.is_nearest(id),
            })
        };
        // The renderer could not make its texture.
        let is_lost = |id| {
            let id = TextureId::File(id);
            textures.knows(id, CONTENT) && textures.sampled(id, CONTENT).is_none()
        };
        self.sprites.place(
            (&self.context.device, &self.context.queue),
            (&data.sprites, &data.camera),
            self.graph_pipeline.resources.motion_vectors.is_some(),
            &self.default_textures.material_views().base_color,
            (texture, is_lost),
        )
    }
}
