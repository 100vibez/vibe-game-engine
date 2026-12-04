//! Uploads material textures with a full set of mipmaps.

use std::sync::OnceLock;

use glam::Vec3;

/// An 8-bit RGBA image.
struct Level {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Level {
    fn size(&self) -> wgpu::Extent3d {
        wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        }
    }
}

/// An image with all its mip levels, ready to be sent to the GPU.
pub(super) struct MipmappedImage {
    levels: Vec<Level>,
    is_srgb: bool,
}

impl MipmappedImage {
    /// Creates all mip levels from 8-bit RGBA pixels.
    ///
    /// Colour textures (`is_srgb`) are averaged in linear light, so that they
    /// keep their brightness in the distance.
    pub fn new((width, height): (u32, u32), pixels: &[u8], is_srgb: bool) -> Self {
        let mut levels = vec![Level {
            width,
            height,
            pixels: pixels.to_vec(),
        }];
        for mip_level in 0..width.max(height).max(1).ilog2() as usize {
            levels.push(half_size(&levels[mip_level], is_srgb));
        }
        Self { levels, is_srgb }
    }

    /// The average colour, in linear light.
    pub fn average_color(&self) -> Vec3 {
        let smallest = self.levels.last().map(|level| level.pixels.as_slice());
        let Some([r, g, b, ..]) = smallest else {
            return Vec3::ONE;
        };
        let decode = |value: &u8| {
            if self.is_srgb {
                SrgbCurve::get().decode(*value)
            } else {
                f32::from(*value) / 255.0
            }
        };
        Vec3::new(decode(r), decode(g), decode(b))
    }

    /// Creates a GPU texture with the image.
    pub fn upload(&self, device: &wgpu::Device, queue: &wgpu::Queue, label: &str) -> wgpu::Texture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: self.levels[0].size(),
            mip_level_count: self.levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if self.is_srgb {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (mip_level, level) in (0..).zip(&self.levels) {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &level.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * level.width),
                    rows_per_image: None,
                },
                level.size(),
            );
        }
        texture
    }
}

/// Averages blocks of 2x2 pixels.
fn half_size(source: &Level, is_srgb: bool) -> Level {
    let (width, height) = ((source.width / 2).max(1), (source.height / 2).max(1));
    let curve = is_srgb.then(SrgbCurve::get);
    let row_of = |y: u32| {
        let row = (source.width * 4) as usize;
        let start = y.min(source.height - 1) as usize * row;
        &source.pixels[start..start + row]
    };
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let rows = [row_of(2 * y), row_of(2 * y + 1)];
        for x in 0..width {
            let left = (2 * x * 4) as usize;
            let right = ((2 * x + 1).min(source.width - 1) * 4) as usize;
            for channel in 0..4 {
                let values = rows.map(|row| [row[left + channel], row[right + channel]]);
                let values = [values[0][0], values[0][1], values[1][0], values[1][1]];
                // Alpha is never sRGB encoded.
                pixels.push(match curve {
                    Some(curve) if channel < 3 => {
                        let sum: f32 = values.iter().map(|v| curve.decode(*v)).sum();
                        curve.encode(sum / 4.0)
                    }
                    _ => {
                        let sum: u32 = values.iter().map(|v| u32::from(*v)).sum();
                        ((sum + 2) / 4) as u8
                    }
                });
            }
        }
    }
    Level {
        width,
        height,
        pixels,
    }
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

    fn black_and_white(width: u32, height: u32) -> Level {
        let pixels = (0..width * height)
            .flat_map(|i| {
                let value = if i % 2 == 0 { 0 } else { 255 };
                [value, value, value, value]
            })
            .collect();
        Level {
            width,
            height,
            pixels,
        }
    }

    // REQ-RND-005
    #[test]
    fn colours_are_averaged_in_linear_light() {
        let level = half_size(&black_and_white(2, 2), true);
        // Half the light is 188 in sRGB. Alpha is a plain average.
        assert_eq!(level.pixels, [188, 188, 188, 128]);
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
        let level = half_size(&black_and_white(2, 2), false);
        assert_eq!(level.pixels, [128, 128, 128, 128]);
    }

    // REQ-RND-005
    #[test]
    fn odd_and_thin_textures_keep_at_least_one_pixel() {
        let level = half_size(&black_and_white(5, 1), false);
        assert_eq!((level.width, level.height), (2, 1));
        assert_eq!(level.pixels.len(), 8);
    }
}
