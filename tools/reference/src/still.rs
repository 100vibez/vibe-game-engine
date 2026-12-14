//! Temporal anti-aliasing of a still picture, judged in light (#298).
//!
//! The reference is the same view drawn 4x4 times larger without anti-aliasing, with its
//! light averaged over each block of 16 samples. Temporal anti-aliasing averages light, before
//! tone mapping, so the two are compared in light with HDR-FLIP. A reference averaged after
//! tone mapping would judge temporal anti-aliasing by a different average at edges of high
//! contrast. Only for scenes without textures: a larger picture reads finer levels of the
//! textures.
//!
//! The same 16 samples are also averaged as temporal anti-aliasing weighs them. What is left
//! against that reference is not a choice of weights.

use image::Rgba32FImage;

use crate::compare;
use crate::flip::{self, Picture};
use crate::motion::renderer;
use crate::scenes::Scene;

/// Samples along each side of a pixel in the reference.
const SCALE: u32 = 4;
/// Frames that temporal anti-aliasing gathers before it is measured.
const FRAMES: u32 = 64;

/// `SAMPLE_FALLOFF` of `temporal.wgsl`.
const SAMPLE_FALLOFF: f32 = 3.0;

/// The errors against one reference.
pub struct Errors {
    /// How the 16 samples of a pixel are averaged.
    pub reference: &'static str,
    /// Mean HDR-FLIP of temporal anti-aliasing.
    pub temporal: f32,
    /// Mean HDR-FLIP of a frame without anti-aliasing.
    pub none: f32,
}

/// HDR-FLIP of each way of anti-aliasing against each reference. The first reference is the
/// plain average, which REQ-RND-021 names.
pub fn run(scene: &Scene) -> Result<Vec<Errors>, String> {
    let large = renderer(scene, false, SCALE)?.render_hdr(1)?;
    let temporal = average(&renderer(scene, true, 1)?.render_hdr(FRAMES)?, 1);
    let none = average(&renderer(scene, false, 1)?.render_hdr(1)?, 1);
    let plain = average(&large, SCALE);
    let exposures = compare::exposures(&plain, &vec![true; plain.pixels.len()]);
    let references = [
        ("Plain average", plain),
        ("Distance weights of TAA", weighted(&large, SCALE, false)),
        ("All weights of TAA", weighted(&large, SCALE, true)),
    ];
    let error = |truth: &Picture, light: &Picture| {
        let seen = flip::hdr(truth, light, exposures);
        seen.iter().sum::<f32>() / seen.len().max(1) as f32
    };
    let errors = references.iter().map(|(reference, truth)| Errors {
        reference,
        temporal: error(truth, &temporal),
        none: error(truth, &none),
    });
    Ok(errors.collect())
}

/// The large picture averaged as `temporal.wgsl` does it. Each of the `scale` x `scale` places
/// in a pixel is one frame: the samples at that place of the pixel and of the eight around it,
/// by their distance from the middle of the pixel. With `squeezed`, light is averaged in the
/// range below 1, so that very bright samples count less.
fn weighted(image: &Rgba32FImage, scale: u32, squeezed: bool) -> Picture {
    let (width, height) = (image.width() / scale, image.height() / scale);
    let pixel = |x: u32, y: u32| {
        let mut sum = [0.0; 3];
        for i in 0..scale * scale {
            let frame = one_frame(image, scale, [x, y], [i % scale, i / scale], squeezed);
            for (sum, value) in sum.iter_mut().zip(frame) {
                *sum += value / (scale * scale) as f32;
            }
        }
        if squeezed {
            unsqueeze(sum)
        } else {
            sum
        }
    };
    let pixels = (0..width * height)
        .map(|i| pixel(i % width, i / width))
        .collect();
    Picture {
        width: width as usize,
        pixels,
    }
}

/// The samples at one `place` of the pixel `at` and of its neighbours, averaged by distance.
fn one_frame(
    image: &Rgba32FImage,
    scale: u32,
    at: [u32; 2],
    place: [u32; 2],
    squeezed: bool,
) -> [f32; 3] {
    let sizes = [image.width() / scale, image.height() / scale];
    let from_middle = place.map(|part| (part as f32 + 0.5) / scale as f32 - 0.5);
    let (mut sum, mut weights) = ([0.0; 3], 0.0);
    for i in 0..9_i32 {
        let step = [i % 3 - 1, i / 3 - 1];
        let source = [0, 1].map(|axis| {
            let pixel = at[axis].saturating_add_signed(step[axis]);
            pixel.min(sizes[axis] - 1) * scale + place[axis]
        });
        let away = [0, 1].map(|axis| step[axis] as f32 + from_middle[axis]);
        let weight = (-SAMPLE_FALLOFF * (away[0] * away[0] + away[1] * away[1])).exp();
        let [r, g, b, _] = image.get_pixel(source[0], source[1]).0;
        let light = if squeezed {
            squeeze([r, g, b])
        } else {
            [r, g, b]
        };
        for (sum, value) in sum.iter_mut().zip(light) {
            *sum += value * weight;
        }
        weights += weight;
    }
    sum.map(|value| value / weights)
}

/// `squeeze` of `temporal.wgsl`.
fn squeeze(light: [f32; 3]) -> [f32; 3] {
    let largest = light.into_iter().fold(0.0, f32::max);
    light.map(|value| value / (1.0 + largest))
}

/// `unsqueeze` of `temporal.wgsl`.
fn unsqueeze(color: [f32; 3]) -> [f32; 3] {
    let largest = color.into_iter().fold(0.0, f32::max);
    color.map(|value| value / (1.0 - largest).max(1e-4))
}

/// The mean light of each block of `scale` x `scale` pixels.
pub(crate) fn average(image: &Rgba32FImage, scale: u32) -> Picture {
    let (width, height) = (image.width() / scale, image.height() / scale);
    let share = 1.0 / (scale * scale) as f32;
    let block = |x: u32, y: u32| {
        let mut sum = [0.0; 3];
        for i in 0..scale * scale {
            let pixel = image.get_pixel(x * scale + i % scale, y * scale + i / scale);
            for (sum, value) in sum.iter_mut().zip(pixel.0) {
                *sum += value * share;
            }
        }
        sum
    };
    let pixels = (0..width * height)
        .map(|i| block(i % width, i / width))
        .collect();
    Picture {
        width: width as usize,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes;

    /// The scenes without textures that have edges in view. In `furnace-*` nothing can be seen
    /// by design, and the bars of `occlusion-thin` have the colour of the wall behind them.
    const WITH_EDGES: [&str; 5] = [
        "sun-metal",
        "sun-plastic",
        "point-light",
        "occlusion-corner",
        "occlusion-objects",
    ];

    // REQ-RND-021, criterion 1. At half the size of each scene, for the software driver of CI.
    #[test]
    fn req_rnd_021_a_still_picture_is_close_to_16_samples() {
        let mut scenes = scenes::all(None);
        scenes.retain(|scene| WITH_EDGES.contains(&scene.name));
        assert_eq!(scenes.len(), WITH_EDGES.len());
        // Open until the end, so that the GPU driver is not unloaded between the pictures.
        let _open = match renderer(&scenes[0], false, 1) {
            Ok(renderer) => renderer,
            Err(err)
                if err.contains("adapter") && std::env::var_os("VIBE_REQUIRE_GPU").is_none() =>
            {
                eprintln!("skipped: {err}");
                return;
            }
            Err(err) => panic!("cannot create renderer: {err}"),
        };
        for scene in &mut scenes {
            scene.size = scene.size.map(|side| side / 2);
            let errors = run(scene).expect("the scene is drawn");
            let errors = errors
                .last()
                .expect("the weights of TAA are the last reference");
            let ratio = errors.temporal / errors.none;
            println!("{}: {ratio:.2} of the error without", scene.name);
            assert!(
                ratio < 0.5,
                "{}: {ratio:.2} of the error without",
                scene.name
            );
        }
    }

    /// The reference has to follow the shader.
    #[test]
    fn the_falloff_is_that_of_the_shader() {
        let shader = include_str!("../../../crates/vibe-renderer/src/shaders/temporal.wgsl");
        let line = format!("const SAMPLE_FALLOFF: f32 = {SAMPLE_FALLOFF:.1};");
        assert!(shader.contains(&line), "the shader has no line '{line}'");
    }

    /// A picture of 3x3 pixels with 4x4 samples each, with the light of `at`.
    fn picture(at: impl Fn(u32, u32) -> f32) -> Rgba32FImage {
        Rgba32FImage::from_fn(12, 12, |x, y| {
            let light = at(x, y);
            image::Rgba([light, light, light, 1.0])
        })
    }

    #[test]
    fn even_light_stays_as_it_is() {
        let even = picture(|_, _| 3.0);
        for pixel in [
            average(&even, 4).pixels[4],
            weighted(&even, 4, false).pixels[4],
            weighted(&even, 4, true).pixels[4],
        ] {
            assert!((pixel[0] - 3.0).abs() < 1e-4, "{pixel:?}");
        }
    }

    /// The weights reach into the pixels around, and the squeezing makes one bright sample
    /// count less.
    #[test]
    fn the_weights_of_taa_are_softer_and_count_bright_samples_less() {
        let middle = picture(|x, y| f32::from((4..8).contains(&x) && (4..8).contains(&y)));
        assert!((average(&middle, 4).pixels[4][0] - 1.0).abs() < 1e-6);
        assert_eq!(average(&middle, 4).pixels[3][0], 0.0);
        let soft = weighted(&middle, 4, false);
        assert!(soft.pixels[4][0] < 1.0 && soft.pixels[3][0] > 0.0);

        let spark = picture(|x, y| if (x, y) == (5, 5) { 1000.0 } else { 1.0 });
        let (light, squeezed) = (weighted(&spark, 4, false), weighted(&spark, 4, true));
        assert!(squeezed.pixels[4][0] < light.pixels[4][0] / 10.0);
    }
}
