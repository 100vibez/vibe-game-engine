//! The encoder of the `block_compression` library on the processor.
//!
//! The engine uses the same library on the GPU, where it is faster. This version is for
//! tools without a GPU and for small textures, and the functions here are shared.
//!
//! BC4 and BC5 blocks come from the encoder of the engine (`bc4`), which is closer to the
//! original than the one of the library (issue #181).

use block_compression::encode::compress_rgba8;
use block_compression::{decode::decompress_blocks_as_rgba8, BC7Settings, CompressionVariant};
use rayon::prelude::*;

use super::{bc4, whole_blocks, EncodeError, TextureEncoder};
use crate::gpu_texture::{Level, MipChain, TextureContent};

/// Identifies the library and how it is used, on the processor and on the GPU.
pub const ID: &str = "block_compression 0.11.0, twice below 42 dB, BC4 and BC5 fitted";

/// Colours that are closer to the original than this are not compressed again, in dB.
/// It is the level of formats with high quality, see `study-texture-compression.md`.
const GOOD_ENOUGH: f64 = 42.0;

/// Rows of blocks that are compressed together.
const ROWS: usize = 16;

/// Compresses textures on the processor with the `block_compression` library.
#[derive(Debug, Clone, Copy, Default)]
pub struct BlockCompressionEncoder;

impl TextureEncoder for BlockCompressionEncoder {
    fn id(&self) -> String {
        ID.to_string()
    }

    fn encode(&self, image: &MipChain) -> Result<Vec<Vec<u8>>, EncodeError> {
        let compress = |careful| -> Vec<Vec<u8>> {
            let variant = variant(image.content, image.has_alpha, careful);
            let levels = image.levels.iter();
            levels
                .map(|level| blocks_of_level(level, image.content, variant))
                .collect()
        };
        let blocks = compress(false);
        Ok(if is_close_enough(image, &blocks[0]) {
            blocks
        } else {
            compress(true)
        })
    }
}

/// The format and the effort for a texture. `careful` takes much longer for colours, and
/// makes no difference for other textures.
#[must_use]
pub fn variant(content: TextureContent, has_alpha: bool, careful: bool) -> CompressionVariant {
    match content {
        // The importer gives no numbers to an encoder.
        TextureContent::Color
        | TextureContent::PremultipliedColor
        | TextureContent::GroundDetail
        | TextureContent::Numbers => CompressionVariant::BC7(match (has_alpha, careful) {
            (false, false) => BC7Settings::opaque_ultra_fast(),
            (false, true) => BC7Settings::opaque_very_fast(),
            (true, false) => BC7Settings::alpha_ultrafast(),
            (true, true) => BC7Settings::alpha_very_fast(),
        }),
        TextureContent::Normal | TextureContent::MetallicRoughness => CompressionVariant::BC5,
        TextureContent::Occlusion => CompressionVariant::BC4,
    }
}

/// Compresses one level on the processor.
#[must_use]
pub fn blocks_of_level(
    level: &Level,
    content: TextureContent,
    variant: CompressionVariant,
) -> Vec<u8> {
    let level = whole_blocks(level, content.channels());
    let row = variant.bytes_per_row(level.width) as usize;
    let mut blocks = vec![0; variant.blocks_byte_size(level.width, level.height)];
    let pixel_rows = level.pixels.par_chunks(level.width as usize * 4 * 4 * ROWS);
    let block_rows = blocks.par_chunks_mut(row * ROWS);
    block_rows.zip(pixel_rows).for_each(|(blocks, pixels)| {
        let height = (blocks.len() / row * 4) as u32;
        match variant {
            CompressionVariant::BC4 | CompressionVariant::BC5 => {
                let channels = content.channels();
                blocks.copy_from_slice(&bc4::encode_level(pixels, level.width, height, channels));
            }
            _ => compress_rgba8(
                variant,
                pixels,
                blocks,
                level.width,
                height,
                level.width * 4,
            ),
        }
    });
    blocks
}

/// Whether the largest level is close enough to the original. Only colours are checked,
/// as there is nothing better for the others.
///
/// The colour below transparent pixels counts as well, because it is mixed with its
/// neighbours when the texture is read.
#[must_use]
pub fn is_close_enough(image: &MipChain, blocks: &[u8]) -> bool {
    if image.content.channels() != 4 {
        return true;
    }
    let level = whole_blocks(&image.levels[0], image.content.channels());
    let variant = variant(image.content, image.has_alpha, false);
    let row = variant.bytes_per_row(level.width) as usize;
    let pixel_rows = level.pixels.par_chunks(level.width as usize * 4 * 4 * ROWS);
    let error: u64 = blocks
        .par_chunks(row * ROWS)
        .zip(pixel_rows)
        .map(|(blocks, pixels)| {
            let mut found = vec![0; pixels.len()];
            let height = (blocks.len() / row * 4) as u32;
            decompress_blocks_as_rgba8(variant, level.width, height, blocks, &mut found);
            squared_error(pixels, &found)
        })
        .sum();
    let values = level.pixels.len() as f64 / 4.0 * 3.0;
    let mean = error as f64 / values / (255.0 * 255.0);
    -10.0 * mean.max(1e-12).log10() >= GOOD_ENOUGH
}

/// Sum over red, green and blue.
fn squared_error(expected: &[u8], found: &[u8]) -> u64 {
    let (expected, found) = (expected.as_chunks::<4>().0, found.as_chunks::<4>().0);
    let pixels = expected.iter().zip(found);
    pixels
        .flat_map(|(e, f)| (0..3).map(|i| u64::from(e[i].abs_diff(f[i])).pow(2)))
        .sum()
}
