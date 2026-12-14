//! The bytes of the GPU encoder, for fixed pictures. Without a GPU the tests are
//! skipped, unless `VIBE_REQUIRE_GPU` is set.

use vibe_assets::gpu_texture::{MipChain, TextureContent, TextureEncoder};
use vibe_renderer::RenderContext;

use super::GpuTextureEncoder;
use crate::render::test_gpu::headless;

/// Soft waves, with a transparent right half if asked for.
fn waves(width: u32, height: u32, transparent_half: bool) -> MipChain {
    let wave = |t: f32| ((t.sin() * 0.4 + 0.5) * 255.0) as u8;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let alpha = if transparent_half && x >= width / 2 {
                0
            } else {
                255
            };
            let (x, y) = (x as f32, y as f32);
            rgba.extend([wave(x * 0.05), wave(y * 0.07), wave((x + y) * 0.03), alpha]);
        }
    }
    MipChain::new((width, height), &rgba, TextureContent::Color)
}

/// Noise, which the fastest setting does not compress well enough. With varying
/// transparency if asked for.
fn noise(width: u32, height: u32, transparent: bool) -> MipChain {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..width * height {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let [r, g, b, a, ..] = state.to_le_bytes();
        rgba.extend([r, g, b, if transparent { a } else { 255 }]);
    }
    MipChain::new((width, height), &rgba, TextureContent::Color)
}

/// The pictures, with a name each.
fn pictures() -> Vec<(&'static str, MipChain)> {
    vec![
        ("waves 256, transparent half", waves(256, 256, true)),
        ("waves 256", waves(256, 256, false)),
        ("waves 2048x1024, in two commands", waves(2048, 1024, false)),
        (
            "waves 516x132, smaller levels on the processor",
            waves(516, 132, false),
        ),
        ("noise 512, transparent", noise(512, 512, true)),
        ("noise 512", noise(512, 512, false)),
        (
            "noise 1024x2048, transparent, in two commands",
            noise(1024, 2048, true),
        ),
    ]
}

/// FNV-1a over all levels: stable across Rust versions, unlike the standard hasher.
fn hash(levels: &[Vec<u8>]) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325_u64;
    for byte in levels.iter().flatten() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

fn encoder() -> Option<(RenderContext, GpuTextureEncoder)> {
    let context = headless(64, 64)?;
    let encoder = GpuTextureEncoder::new(&context.device, &context.queue);
    Some((context, encoder))
}

/// The hashes of the bytes of [`pictures`], for GPUs on which they were recorded. Other
/// GPUs and drivers may round differently and give other bytes.
///
/// The ones of the RTX 2080 Super are those of `GpuBlockCompressor` of block_compression
/// 0.11.0, recorded with wgpu 30.0.2 and the NVIDIA driver 615.78.08 before the engine ran
/// the shader itself (#425).
const PINNED: &[(&str, wgpu::Backend, [u64; 7])] = &[(
    "NVIDIA GeForce RTX 2080 SUPER",
    wgpu::Backend::Vulkan,
    [
        0xbd35_a597_89d4_888a,
        0x20bd_0662_1ca5_1ff8,
        0xb216_7339_c1d2_3de7,
        0x98b7_f361_bb50_7907,
        0x407d_8afb_808c_4082,
        0x569d_2f9d_92ff_dd58,
        0xe7a7_9436_9a8d_0523,
    ],
)];

// A change of wgpu, of the shader or of the dispatch that changes the compressed bytes is
// seen here. If it is intended, `scripts/same_pictures.sh` shows what it does to the
// pictures, and the encoder's ID string changes with the hashes, so that kept files are
// compressed again.
#[test]
fn the_bytes_are_those_of_the_library() {
    let Some((context, encoder)) = encoder() else {
        return;
    };
    let info = context.adapter.get_info();
    let pinned = PINNED
        .iter()
        .find(|(name, backend, _)| *name == info.name && *backend == info.backend);
    let Some((_, _, expected)) = pinned else {
        // Encoding takes about a minute on a software driver, and there is nothing to compare.
        eprintln!("No hashes for {} on {:?}", info.name, info.backend);
        return;
    };
    let found: Vec<u64> = pictures()
        .iter()
        .map(|(_, picture)| hash(&encoder.encode(picture).expect("encode")))
        .collect();
    for ((name, _), (found, expected)) in pictures().iter().zip(found.iter().zip(expected)) {
        assert_eq!(found, expected, "{name}: {found:016x}, not {expected:016x}");
    }
}
