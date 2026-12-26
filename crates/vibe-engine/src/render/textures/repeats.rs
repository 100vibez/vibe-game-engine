//! Which textures can hide their repeats (REQ-RND-085).

use vibe_assets::gpu_texture::TextureContent;
use vibe_assets::{TextureEdges, TextureFilter};

use super::{TextureId, Textures};

impl Textures {
    /// Whether other parts of a texture can be shown at a place without a seam (REQ-RND-085): it
    /// is loaded, repeats, and is read with a filter and with mipmaps.
    pub fn repeats_smoothly(&self, id: TextureId, content: TextureContent) -> bool {
        let Some(texture) = self.loaded.get(&(id, content)).map(|on| &on.texture) else {
            return false;
        };
        let one_pixel = texture.width() == 1 && texture.height() == 1;
        self.samplings.get(&id) == Some(&(TextureFilter::Linear, TextureEdges::Repeat))
            && (texture.mip_level_count() > 1 || one_pixel)
    }
}
