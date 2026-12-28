//! The factors of a clear coat take green and blue of the picture in the slot of the occlusion,
//! which needs red alone. This keeps forward rendering within sixteen sampled textures
//! (ADR-0223).
use super::combined::{png, sized};
use super::{PictureSource, TextureId, Textures};
use crate::render::copies::Makers;
use image::{Rgba, RgbaImage};

impl Textures {
    /// Asks the threads for the texture of a [`TextureId::Coat`]: `coat` has the factor of the
    /// coat in red and the one of its roughness in green, as a file has them.
    pub(in crate::render) fn request_coat(
        &mut self,
        makers: &mut Makers,
        named: (TextureId, &str),
        coat: PictureSource,
        occlusion: Option<PictureSource>,
    ) {
        self.request_combined(makers, named, (coat, occlusion), combined);
    }
}

fn combined(name: &str, coat: &[u8], occlusion: Option<&[u8]>) -> image::ImageResult<Vec<u8>> {
    let coat = image::load_from_memory(coat)?.into_rgba8();
    let decoded = occlusion.and_then(|data| {
        image::load_from_memory(data)
            .inspect_err(|error| {
                log::warn!("Combining textures for {name}: cannot decode the occlusion picture, drawing without it: {error}");
            })
            .ok()
    });
    let occlusion = decoded.map_or_else(
        || RgbaImage::from_pixel(1, 1, Rgba([255; 4])),
        image::DynamicImage::into_rgba8,
    );
    // The one with more pixels decides. The larger of both widths and heights could be a picture
    // far larger than either.
    let pixels = |(width, height): (u32, u32)| u64::from(width) * u64::from(height);
    let sizes = (coat.dimensions(), occlusion.dimensions());
    let size = if pixels(sizes.1) > pixels(sizes.0) {
        sizes.1
    } else {
        sizes.0
    };
    let mut pixels = sized(coat, size);
    let occlusion = sized(occlusion, size);
    for (out, occlusion) in pixels.pixels_mut().zip(occlusion.pixels()) {
        let Rgba([coat, roughness, ..]) = *out;
        let [red, green, blue] = [occlusion[0], coat, roughness].map(as_colour);
        *out = Rgba([red, green, blue, 255]);
    }
    png(&pixels)
}

/// The value of a colour that is read as `value`: the texture keeps colours in sRGB, and a
/// shader gets them in linear light.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn as_colour(value: u8) -> u8 {
    let linear = f32::from(value) / 255.0;
    let encoded = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture((width, height): (u32, u32), pixel: [u8; 4]) -> Vec<u8> {
        png(&RgbaImage::from_pixel(width, height, Rgba(pixel))).expect("a PNG in memory")
    }

    /// What a shader reads of a value of a colour.
    fn read(value: u8) -> f32 {
        let value = f32::from(value) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }

    // REQ-RND-152, criterion 2
    #[test]
    fn req_rnd_152_a_shader_reads_the_factors_of_the_file_in_their_channels() {
        let coat = picture((4, 2), [200, 100, 7, 9]);
        let occlusion = picture((2, 8), [50, 3, 3, 255]);
        let both = combined("test", &coat, Some(&occlusion)).expect("combined");
        let both = image::load_from_memory(&both)
            .expect("decoded")
            .into_rgba8();
        assert_eq!(
            both.dimensions(),
            (2, 8),
            "the one with more pixels decides"
        );
        for pixel in both.pixels() {
            for (found, given) in [(pixel[0], 50.0), (pixel[1], 200.0), (pixel[2], 100.0)] {
                let read = read(found) * 255.0;
                assert!((read - given).abs() <= 1.2, "{given} is read as {read}");
            }
            assert_eq!(pixel[3], 255);
        }
    }

    // REQ-RND-152, criterion 2: a square of the longest sides of the two would take gigabytes.
    #[test]
    fn req_rnd_152_two_long_pictures_do_not_make_a_large_one() {
        let (tall, wide) = ((2, 16384), (16384, 2));
        for (coat, occlusion) in [(tall, wide), (wide, tall)] {
            let pictures = (picture(coat, [255; 4]), picture(occlusion, [128; 4]));
            let both = combined("test", &pictures.0, Some(&pictures.1)).expect("combined");
            let both = image::load_from_memory(&both).expect("decoded");
            assert_eq!((both.width(), both.height()), coat);
        }
    }

    // REQ-RND-152, criterion 2
    #[test]
    fn req_rnd_152_a_coat_without_occlusion_is_not_darkened() {
        let coat = picture((2, 2), [255, 0, 0, 255]);
        for occlusion in [None, Some(&b"no picture"[..])] {
            let both = combined("test", &coat, occlusion).expect("combined");
            let both = image::load_from_memory(&both)
                .expect("decoded")
                .into_rgba8();
            assert!(both.pixels().all(|pixel| pixel.0 == [255, 255, 0, 255]));
        }
    }
}
