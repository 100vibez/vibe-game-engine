//! How the GPU keeps a normal map that has 16 bits for each channel (REQ-ASSET-031).

use vibe_assets::gpu_texture::{GpuTexture, TextureContent};

use crate::render::texture_settings::FineNormals;

/// The form of such a map on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::render) enum Fine {
    /// Whole numbers of 16 bits, as the map has them.
    Numbers,
    /// Floats of 16 bits. Every GPU reads and mixes them, also in a browser. Between a half
    /// and one they have 11 bits, and more below.
    Floats,
}

impl Fine {
    /// Numbers where the device has their format and the settings do not ask for floats.
    pub fn of(device: &wgpu::Device, settings: FineNormals) -> Self {
        let has_numbers = device
            .features()
            .contains(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM);
        match settings {
            FineNormals::Best if has_numbers => Self::Numbers,
            FineNormals::Best | FineNormals::Floats => Self::Floats,
        }
    }

    /// The format in which the GPU keeps a texture of a content, compressed or not, with
    /// one or two bytes for each channel.
    pub fn format(self, kind: (TextureContent, bool, usize)) -> wgpu::TextureFormat {
        use wgpu::TextureFormat as Format;
        use TextureContent::{Color, MetallicRoughness, Normal, Occlusion, PremultipliedColor};
        match kind {
            (_, false, 2) if self == Self::Numbers => Format::Rg16Unorm,
            (_, false, 2) => Format::Rg16Float,
            (Color | PremultipliedColor, true, _) => Format::Bc7RgbaUnormSrgb,
            (Color | PremultipliedColor, false, _) => Format::Rgba8UnormSrgb,
            (Normal | MetallicRoughness, true, _) => Format::Bc5RgUnorm,
            (Normal | MetallicRoughness, false, _) => Format::Rg8Unorm,
            (Occlusion, true, _) => Format::Bc4RUnorm,
            (Occlusion, false, _) => Format::R8Unorm,
        }
    }

    /// The texture with its numbers as floats, if this device keeps it so. The shader reads
    /// the same value from both: a number from 0 to 1.
    pub fn as_floats(self, texture: &GpuTexture) -> Option<GpuTexture> {
        let is_changed = self == Self::Floats && texture.channel_bytes == 2;
        is_changed.then(|| GpuTexture {
            levels: texture.levels.iter().map(|level| floats(level)).collect(),
            ..texture.clone()
        })
    }
}

/// Numbers of 16 bits, low byte first, as floats of 16 bits from 0 to 1.
fn floats(numbers: &[u8]) -> Vec<u8> {
    let numbers = numbers.as_chunks::<2>().0.iter();
    numbers
        .flat_map(|&number| half(f64::from(u16::from_le_bytes(number)) / 65535.0).to_le_bytes())
        .collect()
}

/// The float of 16 bits that is nearest to a value from 0 to 1.
///
/// The value has 64 bits, so that it is rounded once: a value with 32 bits is itself rounded,
/// and near the middle between two floats that sent it to the farther one.
fn half(value: f64) -> u16 {
    let bits = value.to_bits();
    let exponent = (bits >> 52) as i32 - 1023;
    if exponent < -14 {
        // Below the smallest float with a whole mantissa, the steps are all 2^-24.
        return (value * 16_777_216.0).round_ties_even() as u16;
    }
    let (kept, rest) = ((bits >> 42) & 0x3ff, bits & 0x3ff_ffff_ffff);
    let half = (((exponent + 15) as u64) << 10) | kept;
    // A value in the middle goes to the even neighbour. A mantissa that runs over makes
    // the exponent one higher, which is the next float.
    let middle = 1 << 41;
    let up = rest > middle || (rest == middle && half & 1 == 1);
    (half + u64::from(up)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The value of a float of 16 bits from 0 to 1.
    fn value(half: u16) -> f64 {
        let (exponent, mantissa) = (i32::from(half >> 10), f64::from(half & 0x3ff));
        match exponent {
            0 => mantissa * 2f64.powi(-24),
            _ => (1.0 + mantissa / 1024.0) * 2f64.powi(exponent - 15),
        }
    }

    // REQ-ASSET-031, criterion 7
    #[test]
    fn req_asset_031_floats_of_16_bits_keep_at_least_11_bits_of_a_direction() {
        assert_eq!([half(0.0), half(0.5), half(1.0)], [0, 0x3800, 0x3c00]);
        let mut before = 0;
        let mut worst: f64 = 0.0;
        for number in 0..=u16::MAX {
            let exact = f64::from(number) / 65535.0;
            let half = half(exact);
            assert!(half >= before, "{number}");
            before = half;
            // The nearest float is at most half a step away: steps are 2^-11 from a half on.
            let error = (value(half) - exact).abs();
            let step = if exact >= 0.5 {
                2f64.powi(-11)
            } else {
                2f64.powi(-12)
            };
            assert!(error <= step / 2.0 + 1e-9, "{number}: {error}");
            worst = worst.max(error);
        }
        // In parts of a direction, which is twice the value less one: a step of 11 bits.
        assert!(2.0 * worst <= 2.0 / 2048.0 / 2.0 + 1e-9, "{worst}");
        let bytes = floats(&[0, 0, 255, 255, 0, 128]);
        assert_eq!(bytes, [0, 0, 0x00, 0x3c, 0x00, 0x38]);
    }

    // REQ-ASSET-031, criteria 6 and 7
    #[test]
    fn req_asset_031_the_device_decides_the_form_and_a_game_can_ask_for_floats() {
        let Some(gpu) = crate::render::test_gpu::headless(4, 4) else {
            return;
        };
        // The format is asked of every device whose adapter has it.
        let numbers = wgpu::Features::TEXTURE_FORMAT_16BIT_NORM;
        let has_numbers = gpu.adapter.features().contains(numbers);
        assert_eq!(gpu.device.features().contains(numbers), has_numbers);

        let best = Fine::of(&gpu.device, FineNormals::Best);
        let expected = if has_numbers {
            Fine::Numbers
        } else {
            Fine::Floats
        };
        assert_eq!(best, expected);
        assert_eq!(Fine::of(&gpu.device, FineNormals::Floats), Fine::Floats);

        let fine = (TextureContent::Normal, false, 2);
        assert_eq!(Fine::Numbers.format(fine), wgpu::TextureFormat::Rg16Unorm);
        assert_eq!(Fine::Floats.format(fine), wgpu::TextureFormat::Rg16Float);
        let coarse = (TextureContent::Normal, false, 1);
        assert_eq!(Fine::Floats.format(coarse), wgpu::TextureFormat::Rg8Unorm);
    }
}
