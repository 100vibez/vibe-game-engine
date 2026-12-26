//! How textures are kept.

use std::path::PathBuf;
use std::sync::Arc;

use vibe_assets::gpu_texture::{TextureEncoder, TextureImporter};

/// How textures of materials are compressed, and where the result is kept.
///
/// The settings are read when the renderer starts. See
/// [`Game::textures`](crate::Game::textures).
#[derive(Clone)]
pub struct TextureSettings {
    /// What compresses the textures.
    pub compression: TextureCompression,
    /// The folder for compressed textures, so that each image is compressed only once.
    /// It can be deleted at any time. `None` compresses them again at each start.
    ///
    /// The default is `.vibe/Cache/textures` in the folder in which the game runs.
    pub folder: Option<PathBuf>,
    /// How the GPU keeps a normal map that has 16 bits for each channel.
    pub fine_normals: FineNormals,
}
vibe_core::resource!(TextureSettings);

impl Default for TextureSettings {
    fn default() -> Self {
        Self {
            compression: TextureCompression::default(),
            folder: Some(PathBuf::from(".vibe/Cache/textures")),
            fine_normals: FineNormals::default(),
        }
    }
}

/// How the GPU keeps a normal map that has 16 bits for each channel (REQ-ASSET-031).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FineNormals {
    /// As whole numbers of 16 bits where the GPU has that format, and as floats of 16 bits
    /// where it has not, as in a browser.
    #[default]
    Best,
    /// As floats of 16 bits on every GPU. They have 11 bits or more for a direction, so a
    /// game shows on a desktop what it shows in a browser.
    Floats,
}

/// What compresses textures.
///
/// All of them make the same formats, so the choice does not matter for drawing. ADR-0008
/// compares them.
#[derive(Clone, Default)]
pub enum TextureCompression {
    /// Textures are not compressed, and need up to four times the memory.
    Off,
    /// The `block_compression` library, which works on the GPU. The fastest one.
    #[default]
    BlockCompression,
    /// The `texture-compressor` library, which works on the processor. It does not depend
    /// on the GPU and its driver.
    TextureCompressor,
    /// An encoder of the game.
    Custom(Arc<dyn TextureEncoder>),
}

impl TextureSettings {
    /// Creates what prepares the textures. They stay uncompressed on a GPU that cannot
    /// read the compressed formats.
    pub(super) fn importer(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> TextureImporter {
        let readable = device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
        if !readable && !matches!(self.compression, TextureCompression::Off) {
            log::info!("This GPU cannot read BC textures, so they are not compressed");
        }
        let encoder = readable.then(|| self.compression.encoder(device, queue));
        TextureImporter::new(encoder.flatten(), self.folder.clone())
    }
}

impl TextureCompression {
    #[cfg_attr(not(feature = "encoder-block-compression"), allow(unused_variables))]
    fn encoder(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<Arc<dyn TextureEncoder>> {
        match self {
            Self::Off => None,
            Self::Custom(encoder) => Some(Arc::clone(encoder)),
            #[cfg(feature = "encoder-block-compression")]
            Self::BlockCompression => Some(Arc::new(super::GpuTextureEncoder::new(device, queue))),
            #[cfg(feature = "encoder-texture-compressor")]
            Self::TextureCompressor => {
                Some(Arc::new(vibe_assets::gpu_texture::TextureCompressorEncoder))
            }
            #[allow(unreachable_patterns)]
            _ => {
                log::warn!("The chosen texture encoder is not a part of this build");
                None
            }
        }
    }
}
