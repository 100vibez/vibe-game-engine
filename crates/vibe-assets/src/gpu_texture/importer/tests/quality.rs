use block_compression::decode::decompress_blocks_as_rgba8;

use super::super::super::{variant, BlockCompressionEncoder, TextureCompressorEncoder};
use super::*;

const SIDE: u32 = 64;

/// Soft waves in all channels, with a transparent half.
fn waves() -> Vec<u8> {
    let wave = |t: f32| ((t.sin() * 0.4 + 0.5) * 255.0) as u8;
    (0..SIDE * SIDE)
        .flat_map(|i| {
            let (x, y) = ((i % SIDE) as f32, (i / SIDE) as f32);
            let alpha = if x < SIDE as f32 / 2.0 { 0 } else { 255 };
            [wave(x * 0.1), wave(y * 0.13), wave((x + y) * 0.07), alpha]
        })
        .collect()
}

#[test]
fn both_encoders_stay_close_to_every_kind_of_texture() {
    let encoders: [Arc<dyn TextureEncoder>; 2] = [
        Arc::new(BlockCompressionEncoder),
        Arc::new(TextureCompressorEncoder),
    ];
    for encoder in encoders {
        for content in [
            TextureContent::Color,
            TextureContent::Normal,
            TextureContent::MetallicRoughness,
            TextureContent::Occlusion,
        ] {
            let chain = MipChain::new((SIDE, SIDE), &waves(), content);
            let blocks = encoder.encode(&chain).expect("it can be compressed");
            assert_eq!(blocks.len(), chain.levels.len());
            for (level, blocks) in chain.levels.iter().zip(&blocks) {
                let bytes = compressed_bytes(content, level.width, level.height);
                assert_eq!(blocks.len(), bytes, "{} {content:?}", encoder.id());
            }

            let mut found = vec![0; (SIDE * SIDE * 4) as usize];
            let format = variant(content, true, false);
            decompress_blocks_as_rgba8(format, SIDE, SIDE, &blocks[0], &mut found);
            let channels = content.channels();
            let pixels = chain.levels[0].pixels.chunks_exact(channels);
            let error: u32 = pixels
                .zip(found.as_chunks::<4>().0)
                .flat_map(|(e, f)| e.iter().zip(f).map(|(e, f)| u32::from(e.abs_diff(*f))))
                .sum();
            let average = error as f32 / chain.levels[0].pixels.len() as f32;
            let id = encoder.id();
            assert!(average < 2.0, "{id} {content:?}: off by {average} of 255");
        }
    }
}
