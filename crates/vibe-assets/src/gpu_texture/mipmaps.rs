//! The smaller versions of an image.

use std::sync::OnceLock;

use super::{MaskShares, TextureContent};

/// One size of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The pixels, row by row, with [`TextureContent::channels`] bytes each.
    pub pixels: Vec<u8>,
}

/// An image with all its smaller versions, down to a single pixel.
#[derive(Debug, Clone)]
pub struct MipChain {
    /// What the image holds.
    pub content: TextureContent,
    /// The sizes, from the largest to the smallest one. An encoder gets only the largest one
    /// for a picture whose settings turn the others off.
    pub levels: Vec<Level>,
    /// Whether any pixel is transparent. Encoders need to know, because some drop the
    /// transparency of images that they are told to be solid.
    pub has_alpha: bool,
}

impl MipChain {
    /// Makes all sizes from pixels with 8-bit red, green, blue and alpha.
    ///
    /// Colours are averaged in linear light, so that they keep their brightness in the
    /// distance. Directions are averaged as directions.
    #[must_use]
    pub fn new((width, height): (u32, u32), rgba: &[u8], content: TextureContent) -> Self {
        let mut levels = vec![Level {
            width,
            height,
            pixels: kept_channels(rgba, content),
        }];
        for level in 0..width.max(height).max(1).ilog2() as usize {
            levels.push(half_size(&levels[level], content));
        }
        if content == TextureContent::GroundDetail {
            super::spread::widen_ground(&mut levels);
        }
        let has_alpha =
            content.channels() == 4 && rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 255);
        Self {
            content,
            levels,
            has_alpha,
        }
    }

    /// The average colour, in linear light. White if the image holds no colours.
    #[must_use]
    pub fn average_color(&self) -> [f32; 3] {
        let numbers = [TextureContent::GroundDetail, TextureContent::Numbers];
        let has_colours = !numbers.contains(&self.content);
        let smallest = self.levels.last().filter(|_| has_colours);
        match smallest.map(|level| level.pixels.as_slice()) {
            Some(&[r, g, b, _]) => [r, g, b].map(|value| SrgbCurve::get().decode(value)),
            _ => [1.0; 3],
        }
    }

    /// How much of the image a mask keeps. `None` if it holds no colours or is solid.
    #[must_use]
    pub fn mask_shares(&self) -> Option<MaskShares> {
        let is_masked = self.content == TextureContent::Color && self.has_alpha;
        let largest = self.levels.first().filter(|_| is_masked)?;
        Some(MaskShares::of(&largest.pixels))
    }
}

/// The full size of an image, with the channels that the GPU needs.
#[must_use]
pub(super) fn full_size(
    (width, height): (u32, u32),
    rgba: &[u8],
    content: TextureContent,
) -> Level {
    Level {
        width,
        height,
        pixels: kept_channels(rgba, content),
    }
}

/// Takes the channels that the GPU needs.
fn kept_channels(rgba: &[u8], content: TextureContent) -> Vec<u8> {
    let pixels = rgba.as_chunks::<4>().0.iter();
    match content {
        TextureContent::Color | TextureContent::Numbers => rgba.to_vec(),
        TextureContent::PremultipliedColor => pixels.flat_map(premultiplied).collect(),
        TextureContent::Normal => pixels
            .flat_map(|p| stored_direction(p[0], p[1], p[2]))
            .collect(),
        TextureContent::GroundDetail => pixels.flat_map(|p| [p[0], p[1], p[2], p[3]]).collect(),
        TextureContent::MetallicRoughness => pixels.flat_map(|p| [p[1], p[2]]).collect(),
        TextureContent::Occlusion => pixels.map(|p| p[0]).collect(),
    }
}

/// A colour times its transparency, in linear light.
fn premultiplied(&[r, g, b, a]: &[u8; 4]) -> [u8; 4] {
    let (curve, part) = (SrgbCurve::get(), f32::from(a) / 255.0);
    let [r, g, b] = [r, g, b].map(|value| curve.encode(curve.decode(value) * part));
    [r, g, b, a]
}

/// X and Y of a direction that a file stores with all three parts.
///
/// Z is calculated from them later, which is only right for directions of length 1 that
/// point away from the surface. Some files have others.
fn stored_direction(x: u8, y: u8, z: u8) -> [u8; 2] {
    let direction = [x, y, z].map(|value| f32::from(value) / 127.5 - 1.0);
    let length = direction.iter().map(|part| part * part).sum::<f32>().sqrt();
    if direction[2] >= 0.0 && (length - 1.0).abs() < 0.02 {
        return [x, y];
    }
    to_bytes([direction[0], direction[1], direction[2].max(0.0)])
}

/// X and Y of a direction of any length.
fn to_bytes([x, y, z]: [f32; 3]) -> [u8; 2] {
    let length = (x * x + y * y + z * z).sqrt();
    // A direction without a length is one that points straight up.
    let scale = if length > 1e-6 { 1.0 / length } else { 0.0 };
    [x, y].map(|part| ((part * scale + 1.0) * 127.5).round() as u8)
}

/// The direction that belongs to stored X and Y. The shaders calculate the same.
fn direction([x, y]: [u8; 2]) -> [f32; 3] {
    let [x, y] = [x, y].map(|value| f32::from(value) / 127.5 - 1.0);
    [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()]
}

/// Averages blocks of 2x2 pixels.
fn half_size(source: &Level, content: TextureContent) -> Level {
    let channels = content.channels();
    let (width, height) = ((source.width / 2).max(1), (source.height / 2).max(1));
    let row_of = |y: u32| {
        let row = source.width as usize * channels;
        let start = y.min(source.height - 1) as usize * row;
        &source.pixels[start..start + row]
    };
    let mut pixels = Vec::with_capacity(width as usize * height as usize * channels);
    for y in 0..height {
        let rows = [row_of(2 * y), row_of(2 * y + 1)];
        for x in 0..width {
            let left = 2 * x as usize * channels;
            let right = (2 * x + 1).min(source.width - 1) as usize * channels;
            let four = [
                &rows[0][left..left + channels],
                &rows[0][right..right + channels],
                &rows[1][left..left + channels],
                &rows[1][right..right + channels],
            ];
            average(four, content, &mut pixels);
        }
    }
    Level {
        width,
        height,
        pixels,
    }
}

/// Adds the average of four pixels.
fn average(four: [&[u8]; 4], content: TextureContent, pixels: &mut Vec<u8>) {
    let plain = |channel: usize| {
        let sum: u32 = four.iter().map(|pixel| u32::from(pixel[channel])).sum();
        ((sum + 2) / 4) as u8
    };
    match content {
        TextureContent::Color | TextureContent::PremultipliedColor => {
            let curve = SrgbCurve::get();
            for channel in 0..3 {
                let sum: f32 = four.iter().map(|pixel| curve.decode(pixel[channel])).sum();
                pixels.push(curve.encode(sum / 4.0));
            }
            // Alpha is never sRGB encoded.
            pixels.push(plain(3));
        }
        TextureContent::Normal => pixels.extend(mean_direction(four)),
        TextureContent::GroundDetail => {
            pixels.extend(mean_direction(four));
            pixels.extend([plain(2), plain(3)]);
        }
        TextureContent::MetallicRoughness => pixels.extend([plain(0), plain(1)]),
        TextureContent::Occlusion => pixels.push(plain(0)),
        TextureContent::Numbers => pixels.extend([0, 1, 2, 3].map(plain)),
    }
}

/// X and Y of the mean of four directions.
fn mean_direction(four: [&[u8]; 4]) -> [u8; 2] {
    let mut sum = [0.0; 3];
    for pixel in four {
        for (sum, part) in sum.iter_mut().zip(direction([pixel[0], pixel[1]])) {
            *sum += part;
        }
    }
    to_bytes(sum)
}

/// The curve of sRGB as tables, because calculating it for each pixel takes longer than
/// everything else that is done with it.
struct SrgbCurve {
    /// Light of each value.
    light: [f32; 256],
    /// Light from which on a value is rounded up to the next one.
    rounds_up: [f32; 256],
    /// The value for evenly spaced amounts of light, rounded down.
    first_guess: [u8; Self::GUESSES + 1],
}

impl SrgbCurve {
    const GUESSES: usize = 1024;

    fn get() -> &'static Self {
        static CURVE: OnceLock<SrgbCurve> = OnceLock::new();
        CURVE.get_or_init(|| {
            let rounds_up = std::array::from_fn(|i| match i {
                255 => f32::INFINITY,
                _ => srgb_to_linear(i as f32 + 0.5),
            });
            Self {
                light: std::array::from_fn(|i| srgb_to_linear(i as f32)),
                first_guess: std::array::from_fn(|i| {
                    let light = i as f32 / Self::GUESSES as f32;
                    rounds_up.partition_point(|limit| *limit <= light) as u8
                }),
                rounds_up,
            }
        })
    }

    fn decode(&self, value: u8) -> f32 {
        self.light[usize::from(value)]
    }

    /// The value that is closest to an amount of light from 0 to 1.
    fn encode(&self, light: f32) -> u8 {
        let guess = (light * Self::GUESSES as f32) as usize;
        let mut value = self.first_guess[guess.min(Self::GUESSES)];
        while self.rounds_up[usize::from(value)] <= light {
            value += 1;
        }
        value
    }
}

/// Light from 0 to 1 of a value from 0 to 255.
fn srgb_to_linear(value: f32) -> f32 {
    let value = value / 255.0;
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn black_and_white(width: u32, height: u32, content: TextureContent) -> MipChain {
        let rgba: Vec<u8> = (0..width * height)
            .flat_map(|i| [if i % 2 == 0 { 0 } else { 255 }; 4])
            .collect();
        MipChain::new((width, height), &rgba, content)
    }

    // REQ-RND-005
    #[test]
    fn colours_are_averaged_in_linear_light() {
        let chain = black_and_white(2, 2, TextureContent::Color);
        // Half the light is 188 in sRGB. Alpha is a plain average.
        assert_eq!(chain.levels[1].pixels, [188, 188, 188, 128]);
        assert!(chain.has_alpha);
        assert!((chain.average_color()[0] - 0.5).abs() < 0.01);
    }

    // REQ-RND-044, criterion 4
    #[test]
    fn req_rnd_044_what_is_below_transparent_pixels_adds_no_colour() {
        // Two white pixels, one that is half transparent, and green that is not seen.
        let (white, half) = ([255; 4], [255, 255, 255, 128]);
        let rgba = [white, white, half, [0, 255, 0, 0]].concat();
        let chain = MipChain::new((2, 2), &rgba, TextureContent::PremultipliedColor);

        // Half the light is 188 in sRGB.
        let stored = [white, white, [188, 188, 188, 128], [0; 4]].concat();
        assert_eq!(chain.levels[0].pixels, stored);
        assert!(chain.has_alpha);
        // The light of the smaller version is as much as its alpha: it is still white.
        let [r, g, b, a] = chain.levels[1].pixels[..] else {
            panic!("one pixel");
        };
        assert_eq!((r, g, a), (b, b, 160));
        let light = SrgbCurve::get().decode(r);
        assert!((light - f32::from(a) / 255.0).abs() < 0.01, "{light}");
    }

    #[test]
    fn the_tables_agree_with_the_curve() {
        let curve = SrgbCurve::get();
        for value in 0..=255 {
            assert_eq!(curve.encode(curve.decode(value)), value);
        }
        for i in 0..=10_000 {
            let light = i as f32 / 10_000.0;
            let exact = if light <= 0.003_130_8 {
                light * 12.92
            } else {
                1.055 * light.powf(1.0 / 2.4) - 0.055
            };
            let difference = f32::from(curve.encode(light)) - exact * 255.0;
            assert!(difference.abs() < 0.51, "{light}: off by {difference}");
        }
    }

    // REQ-RND-005
    #[test]
    fn data_is_averaged_as_it_is() {
        let chain = black_and_white(2, 2, TextureContent::MetallicRoughness);
        assert_eq!(chain.levels[1].pixels, [128, 128]);
        let chain = black_and_white(2, 2, TextureContent::Occlusion);
        assert_eq!(chain.levels[1].pixels, [128]);
    }

    // REQ-RND-005
    #[test]
    fn odd_and_thin_textures_keep_at_least_one_pixel() {
        let chain = black_and_white(5, 1, TextureContent::Color);
        let sizes: Vec<_> = chain.levels.iter().map(|l| (l.width, l.height)).collect();
        assert_eq!(sizes, [(5, 1), (2, 1), (1, 1)]);
        assert_eq!(chain.levels[1].pixels.len(), 8);
    }

    #[test]
    fn only_the_channels_that_are_needed_are_kept() {
        let pixel = [10, 20, 30, 255];
        let kept = |content| {
            MipChain::new((1, 1), &pixel, content).levels[0]
                .pixels
                .clone()
        };
        assert_eq!(kept(TextureContent::Color), pixel);
        assert_eq!(kept(TextureContent::MetallicRoughness), [20, 30]);
        assert_eq!(kept(TextureContent::Occlusion), [10]);
    }

    // REQ-RND-025
    #[test]
    fn directions_that_are_too_short_are_made_longer() {
        // Half as long as it should be, 45 degrees to the side.
        let part = ((0.5 * 0.5_f32.sqrt() + 1.0) * 127.5).round() as u8;
        let [x, y] = stored_direction(part, 128, part);
        let [x, _, z] = direction([x, y]);
        assert!((x - z).abs() < 0.02, "{x} and {z} should be equal");
        // Directions into the surface lie on it.
        let [x, y] = stored_direction(255, 128, 60);
        assert!(direction([x, y])[2] < 0.1);
    }

    // REQ-RND-025
    #[test]
    fn opposite_directions_average_to_the_one_between_them() {
        // Two pixels that lean 45 degrees to the left, and two to the right.
        let (left, right) = ([37, 128, 218, 255], [218, 128, 218, 255]);
        let rgba = [left, right, left, right].concat();
        let chain = MipChain::new((2, 2), &rgba, TextureContent::Normal);
        let pixels = &chain.levels[1].pixels;
        let [x, y, z] = direction([pixels[0], pixels[1]]);
        assert!(x.abs() < 0.01 && y.abs() < 0.01 && z > 0.99, "{x} {y} {z}");
    }
}
