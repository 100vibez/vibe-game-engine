//! The encoder of the `texture-compressor` library.

use texture_compressor::{encode_parallel, Effort, Format, ImageView, Settings};

use super::{EncodeError, TextureEncoder};
use crate::gpu_texture::{Level, MipChain, TextureContent};

/// Compresses textures on the processor with the `texture-compressor` library. It needs
/// no GPU, and gives the same result on every machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct TextureCompressorEncoder;

impl TextureEncoder for TextureCompressorEncoder {
    fn id(&self) -> String {
        "texture-compressor 0.2.4, fast".to_string()
    }

    fn encode(&self, image: &MipChain) -> Result<Vec<Vec<u8>>, EncodeError> {
        let levels = image.levels.iter();
        levels
            .map(|level| blocks_of_level(level, image.content))
            .collect()
    }
}

fn blocks_of_level(level: &Level, content: TextureContent) -> Result<Vec<u8>, EncodeError> {
    let (width, height, pixels) = (level.width, level.height, &level.pixels);
    let row = width as usize * content.channels();
    let (view, format) = match content {
        // The importer gives no numbers to an encoder.
        TextureContent::Color
        | TextureContent::PremultipliedColor
        | TextureContent::GroundDetail
        | TextureContent::Numbers => (ImageView::rgba8(pixels, width, height, row), Format::Bc7),
        TextureContent::Normal | TextureContent::MetallicRoughness => {
            (ImageView::rg8(pixels, width, height, row), Format::Bc5)
        }
        TextureContent::Occlusion => (ImageView::r8(pixels, width, height, row), Format::Bc4),
    };
    view.and_then(|view| encode_parallel(view, &Settings::new(format, Effort::Fast)))
        .map_err(|err| EncodeError(err.to_string()))
}
