//! Compares two pictures in linear light.

use image::{Rgba32FImage, RgbaImage};

use crate::engine::pixel;
use crate::flip::{self, Exposures, Picture};
use crate::scenes::{Part, Scene};

/// Keeps dark pixels from dominating the error.
const DARK: f32 = 0.01;

/// How far a picture is from the reference. Only pixels that objects cover
/// completely count.
#[derive(Debug, PartialEq)]
pub struct Difference {
    /// Light of the whole picture, as a part of the light of the reference.
    pub brightness: f32,
    /// Average of the difference, as a part of the light of the reference.
    pub mean: f32,
    /// Average of the squared difference, relative to the light of each pixel.
    pub squared: f32,
}

/// Light at a place whose answer is known, in both pictures.
pub struct KnownResult {
    pub expected: f32,
    pub reference: f32,
    pub engine: f32,
}

pub fn difference(reference: &Rgba32FImage, engine: &Rgba32FImage) -> Difference {
    let (mut light, mut engine_light, mut distance, mut squared, mut count) =
        (0.0, 0.0, 0.0, 0.0, 0.0);
    for (expected, found) in covered(reference, engine) {
        for (e, f) in expected.into_iter().zip(found) {
            light += f64::from(e);
            engine_light += f64::from(f);
            distance += f64::from((f - e).abs());
            squared += f64::from((f - e).powi(2) / (e * e + DARK));
            count += 1.0;
        }
    }
    Difference {
        brightness: (engine_light / light) as f32,
        mean: (distance / light) as f32,
        squared: (squared / count) as f32,
    }
}

fn covered<'a>(
    reference: &'a Rgba32FImage,
    engine: &'a Rgba32FImage,
) -> impl Iterator<Item = ([f32; 3], [f32; 3])> + 'a {
    reference
        .pixels()
        .zip(engine.pixels())
        .filter(|(expected, _)| expected.0[3] > 0.999)
        .map(|(expected, found)| {
            let colour = |p: &image::Rgba<f32>| [p.0[0], p.0[1], p.0[2]];
            (colour(expected), colour(found))
        })
}

/// Looks at the places with a known answer.
pub fn known(scene: &Scene, reference: &Rgba32FImage, engine: &Rgba32FImage) -> Vec<KnownResult> {
    scene
        .known
        .iter()
        .map(|known| {
            let centre = pixel(scene, known.place);
            KnownResult {
                expected: known.light,
                reference: around(reference, centre),
                engine: around(engine, centre),
            }
        })
        .collect()
}

/// What a person sees of the difference, from 0 to 1. Average over the pixels
/// that objects cover completely.
pub fn seen(part: Part, reference: &Rgba32FImage, engine: &Rgba32FImage) -> f32 {
    let picture = |image: &Rgba32FImage| Picture {
        width: image.width() as usize,
        pixels: image.pixels().map(|p| [p.0[0], p.0[1], p.0[2]]).collect(),
    };
    let covered: Vec<bool> = reference.pixels().map(|p| p.0[3] > 0.999).collect();
    let (reference, engine) = (picture(reference), picture(engine));
    let map = match part {
        Part::Light => flip::hdr(&reference, &engine, exposures(&reference, &covered)),
        Part::Occlusion { .. } => flip::ldr(&reference, &engine),
    };
    let values = || map.iter().zip(&covered).filter(|(_, c)| **c);
    values().map(|(value, _)| value).sum::<f32>() / values().count().max(1) as f32
}

/// Exposures from the brightest place to the median, as FLIP proposes. Places
/// without light do not count: a picture that is mostly black would be judged
/// with exposures that nobody uses, and that show only noise.
pub(crate) fn exposures(reference: &Picture, covered: &[bool]) -> Exposures {
    let pixels = reference.pixels.iter().zip(covered);
    let mut light: Vec<f32> = pixels
        .filter(|(_, covered)| **covered)
        .map(|(colour, _)| flip::luminance(*colour))
        .collect();
    let mean = light.iter().sum::<f32>() / light.len().max(1) as f32;
    light.retain(|value| *value > 0.01 * mean);
    light.sort_by(f32::total_cmp);
    match light.last() {
        Some(brightest) => Exposures::from_light(*brightest, light[light.len() / 2]),
        None => Exposures::from_light(1.0, 1.0),
    }
}

/// Average light in a block of 9x9 pixels.
fn around(image: &Rgba32FImage, (x, y): (u32, u32)) -> f32 {
    let mut sum = 0.0;
    for offset in 0..81 {
        let [r, g, b, _] = image.get_pixel(x + offset % 9 - 4, y + offset / 9 - 4).0;
        sum += (r + g + b) / 3.0;
    }
    sum / 81.0
}

/// The reference, the engine and their difference, below each other. In the
/// difference, red is too bright and blue is too dark. Full colour is an error
/// of half of the light.
pub fn picture(reference: &Rgba32FImage, engine: &Rgba32FImage) -> RgbaImage {
    let (width, height) = reference.dimensions();
    RgbaImage::from_fn(width, height * 3, |x, y| {
        let expected = reference.get_pixel(x, y % height).0;
        let found = engine.get_pixel(x, y % height).0;
        let colour = match y / height {
            0 => [expected[0], expected[1], expected[2]].map(display),
            1 => [found[0], found[1], found[2]].map(display),
            _ if expected[3] < 0.999 => [0; 3],
            _ => {
                let light = |p: [f32; 4]| (p[0] + p[1] + p[2]) / 3.0;
                let error = (light(found) - light(expected)) / (light(expected) + DARK);
                let strength = ((error.abs() * 2.0).min(1.0) * 255.0) as u8;
                if error > 0.0 {
                    [strength, 0, 0]
                } else {
                    [0, strength / 2, strength]
                }
            }
        };
        image::Rgba([colour[0], colour[1], colour[2], 255])
    })
}

/// Encodes light for a display, without a tone curve.
fn display(light: f32) -> u8 {
    let value = light.clamp(0.0, 1.0);
    let encoded = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn equal_pictures_have_no_difference() {
        let image = Rgba32FImage::from_pixel(4, 4, Rgba([0.2, 3.0, 0.0, 1.0]));
        let result = difference(&image, &image);
        assert_eq!(
            (result.brightness, result.mean, result.squared),
            (1.0, 0.0, 0.0)
        );
    }

    #[test]
    fn the_sky_does_not_count() {
        let reference = Rgba32FImage::from_fn(2, 1, |x, _| Rgba([1.0, 1.0, 1.0, x as f32]));
        // Twice the light on the object, and anything where the sky is.
        let engine = Rgba32FImage::from_fn(2, 1, |x, _| {
            let light = if x == 0 { 900.0 } else { 2.0 };
            Rgba([light, light, light, 1.0])
        });
        let result = difference(&reference, &engine);
        assert_eq!((result.brightness, result.mean), (2.0, 1.0));
        assert!((result.squared - 1.0 / 1.01).abs() < 1e-5);
    }

    // REQ-RND-019, criterion 4
    #[test]
    fn a_larger_difference_is_seen_more() {
        let grey = |light: f32| Rgba32FImage::from_pixel(8, 8, Rgba([light, light, light, 1.0]));
        for part in [Part::Light, Part::Occlusion { radius: 0.5 }] {
            let seen = |engine| seen(part, &grey(0.5), &grey(engine));
            assert_eq!(seen(0.5), 0.0);
            assert!(seen(0.55) > 0.01, "{part:?}: {}", seen(0.55));
            assert!(seen(0.8) > seen(0.55) + 0.05, "{part:?}");
        }
    }

    #[test]
    fn the_map_shows_the_direction_of_the_error() {
        let grey = |light: f32| Rgba32FImage::from_pixel(1, 1, Rgba([light, light, light, 1.0]));
        let colour = |engine| picture(&grey(0.5), &grey(engine)).get_pixel(0, 2).0;
        assert_eq!(colour(0.5), [0, 0, 0, 255]);
        assert!(colour(0.6)[0] > 80 && colour(0.6)[2] == 0);
        assert!(colour(0.4)[2] > 80 && colour(0.4)[0] == 0);
    }
}
