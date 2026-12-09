//! Compressing textures.

#[cfg(feature = "encoder-block-compression")]
mod bc4;
#[cfg(feature = "encoder-block-compression")]
pub mod block_compression_encoder;
#[cfg(feature = "encoder-texture-compressor")]
pub mod texture_compressor_encoder;

use thiserror::Error;

use super::{Level, MipChain};

/// A texture could not be compressed.
#[derive(Debug, Error)]
#[error("{0}")]
pub struct EncodeError(pub String);

/// Compresses textures into blocks that a GPU reads directly.
///
/// Implement this to use an encoder of your own. The formats are fixed by the
/// [content](super::TextureContent): BC7 for colours, BC5 for normals and for roughness
/// with metalness, and BC4 for occlusion.
pub trait TextureEncoder: Send + Sync {
    /// Identifies the encoder, its version and its settings. Compressed files are kept
    /// for each of them, so it has to change when the result changes.
    fn id(&self) -> String;

    /// Compresses all levels. The result has one entry for each, with
    /// [`compressed_bytes`](super::compressed_bytes) bytes.
    ///
    /// The sides of the largest level are multiples of 4. Those of the last ones are
    /// not, and their blocks are filled up with pixels of the border.
    ///
    /// Several threads call this at the same time.
    ///
    /// # Errors
    ///
    /// Returns an error if the texture cannot be compressed. It is then used as it is.
    fn encode(&self, image: &MipChain) -> Result<Vec<Vec<u8>>, EncodeError>;
}

/// Red, green, blue and alpha of a level, with sides that are multiples of 4. Missing
/// pixels repeat the border, and missing channels are 0.
#[cfg(feature = "encoder-block-compression")]
pub(super) fn whole_blocks(level: &Level, channels: usize) -> Level {
    let (width, height) = (
        level.width.next_multiple_of(4),
        level.height.next_multiple_of(4),
    );
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (x, y) = (x.min(level.width - 1), y.min(level.height - 1));
            let start = (y * level.width + x) as usize * channels;
            let mut pixel = [0, 0, 0, 255];
            pixel[..channels].copy_from_slice(&level.pixels[start..start + channels]);
            pixels.extend(pixel);
        }
    }
    Level {
        width,
        height,
        pixels,
    }
}
