//! How the GPU keeps a normal map that has 16 bits for each channel (REQ-ASSET-031).

use vibe_assets::gpu_texture::{GpuTexture, TextureContent};

use super::{TextureId, Textures};
use crate::render::texture_settings::FineNormals;

/// The form of such a map on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::render) enum Fine {
    /// Whole numbers of 16 bits, as the map has them.
    Numbers,
    /// Floats of 16 bits, which every GPU reads and mixes, also in a browser. They hold the
    /// direction itself, from -1 to 1, so that their finest steps are around a level surface:
    /// under a slope of 0.03 they are finer than the whole numbers.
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
        use TextureContent::{
            Color, GroundDetail, MetallicRoughness, Normal, Numbers, Occlusion, PremultipliedColor,
        };
        match kind {
            (GroundDetail, true, _) => Format::Bc7RgbaUnorm,
            (GroundDetail | Numbers, ..) => Format::Rgba8Unorm,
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

    /// The texture as this device keeps it: with its numbers of 16 bits as floats, if the
    /// device keeps them so. The floats are directions with a sign, which the shader takes as
    /// they are ([`Self::has_sign`]); the whole numbers go from 0 to 1.
    ///
    /// A thread that makes textures calls it, so the thread that draws only sends the bytes
    /// to the GPU.
    pub fn in_form(self, mut texture: GpuTexture) -> GpuTexture {
        if self == Self::Floats && texture.channel_bytes == 2 {
            for level in &mut texture.levels {
                *level = floats(level);
            }
        }
        texture
    }

    /// Whether a texture that the GPU keeps in `format` holds directions with a sign, and not
    /// numbers from 0 to 1: the floats that [`Self::in_form`] makes, and nothing else.
    pub fn has_sign(format: wgpu::TextureFormat) -> bool {
        format == wgpu::TextureFormat::Rg16Float
    }
}

impl Textures {
    /// Whether the loaded normal map of a picture holds directions with a sign. The shader
    /// that reads the map has to know (REQ-ASSET-031, criterion 8).
    pub fn normal_has_sign(&self, id: TextureId) -> bool {
        let map = self.loaded.get(&(id, TextureContent::Normal));
        map.is_some_and(|map| Fine::has_sign(map.texture.format()))
    }
}

/// Numbers of 16 bits, low byte first, as floats of 16 bits from -1 to 1: twice the number
/// less one, which is what the shader makes of a whole number.
fn floats(numbers: &[u8]) -> Vec<u8> {
    let numbers = numbers.as_chunks::<2>().0.iter();
    numbers
        .flat_map(|&number| {
            let direction = f64::from(u16::from_le_bytes(number)) / 65535.0 * 2.0 - 1.0;
            half(direction).to_le_bytes()
        })
        .collect()
}

/// The float of 16 bits that is nearest to a value from -1 to 1.
///
/// The value has 64 bits, so that it is rounded once: a value with 32 bits is itself rounded,
/// and near the middle between two floats that sent it to the farther one.
fn half(value: f64) -> u16 {
    let sign = u16::from(value.is_sign_negative()) << 15;
    sign | half_of_size(value.abs())
}

/// The float of 16 bits without a sign that is nearest to a value from 0 to 1.
fn half_of_size(value: f64) -> u16 {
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

    /// The value of a float of 16 bits.
    fn value(half: u16) -> f64 {
        let (exponent, mantissa) = (i32::from((half >> 10) & 0x1f), f64::from(half & 0x3ff));
        let size = match exponent {
            0 => mantissa * 2f64.powi(-24),
            _ => (1.0 + mantissa / 1024.0) * 2f64.powi(exponent - 15),
        };
        if half & 0x8000 == 0 {
            size
        } else {
            -size
        }
    }

    /// The step between two floats of 16 bits around a size.
    fn step_at(size: f64) -> f64 {
        let exponent = size.log2().floor().max(-14.0);
        2f64.powf(exponent - 10.0)
    }

    // REQ-ASSET-031, criterion 8
    #[test]
    fn req_asset_031_floats_of_16_bits_hold_the_direction_with_a_sign() {
        let known = [0.0, 0.5, 1.0, -0.5, -1.0].map(half);
        assert_eq!(known, [0, 0x3800, 0x3c00, 0xb800, 0xbc00]);
        let mut before = f64::MIN;
        // The step of whole numbers of 16 bits, in parts of a direction.
        let whole = 2.0 / 65535.0;
        for number in 0..=u16::MAX {
            let exact = f64::from(number) / 65535.0 * 2.0 - 1.0;
            let kept = value(half(exact));
            assert!(kept >= before, "{number}");
            before = kept;
            // The nearest float is at most half a step away.
            let step = step_at(exact.abs());
            assert!((kept - exact).abs() <= step / 2.0 + 1e-12, "{number}");
            // Around a level surface the floats are finer than the whole numbers, and they
            // are never coarser than floats that hold 0 to 1, whose step is 1/1,024 of a
            // direction above the middle.
            if exact.abs() < 0.03 {
                assert!(step < whole, "{number}: {step}");
            }
            assert!(step <= 1.0 / 1024.0, "{number}: {step}");
        }
        // The lowest number, the highest, and the first above the middle: 1/65,535.
        let bytes = floats(&[0, 0, 255, 255, 0, 128]);
        assert_eq!(bytes, [0x00, 0xbc, 0x00, 0x3c, 0x00, 0x01]);
        assert!((value(0x0100) - 1.0 / 65535.0).abs() < 2f64.powi(-25));
    }

    // REQ-ASSET-031, criteria 6 and 7: a texture gets the form of the device where it is made,
    // and only a map of 16 bits on a device that keeps floats is changed.
    #[test]
    fn req_asset_031_a_texture_is_given_the_form_of_the_device() {
        let texture = |channel_bytes| GpuTexture {
            content: TextureContent::Normal,
            is_compressed: false,
            channel_bytes,
            width: 1,
            height: 1,
            average_color: [1.0; 3],
            mask_shares: None,
            levels: vec![vec![0, 0, 255, 255]],
        };
        assert_eq!(Fine::Numbers.in_form(texture(2)), texture(2));
        assert_eq!(Fine::Floats.in_form(texture(1)), texture(1));
        let floats = Fine::Floats.in_form(texture(2));
        assert_eq!(floats.levels, [[0x00, 0xbc, 0x00, 0x3c]]);
        assert_eq!(floats.channel_bytes, 2);
        // Only the format of the floats holds directions with a sign (criterion 8).
        let normals = |bytes| (TextureContent::Normal, false, bytes);
        assert!(Fine::has_sign(Fine::Floats.format(normals(2))));
        assert!(!Fine::has_sign(Fine::Floats.format(normals(1))));
        assert!(!Fine::has_sign(Fine::Numbers.format(normals(2))));
    }

    // REQ-ASSET-031, criteria 6 and 7
    #[test]
    fn req_asset_031_the_device_decides_the_form_and_a_game_can_ask_for_floats() {
        let Some(gpu) = crate::render::test_gpu::headless(4, 4) else {
            return;
        };
        // The format is asked of every device whose adapter has it and mixes its pixels.
        let numbers = wgpu::Features::TEXTURE_FORMAT_16BIT_NORM;
        let mixes = wgpu::TextureFormatFeatureFlags::FILTERABLE;
        let has_numbers = gpu.adapter.features().contains(numbers) && {
            let format = wgpu::TextureFormat::Rg16Unorm;
            let flags = gpu.adapter.get_texture_format_features(format).flags;
            flags.contains(mixes)
        };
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
