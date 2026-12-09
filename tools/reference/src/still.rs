//! Temporal anti-aliasing of a still picture, judged in light (#298).
//!
//! The reference is the same view drawn 4x4 times larger without anti-aliasing, with its
//! light averaged over each block of 16 samples. Temporal anti-aliasing averages light, before
//! tone mapping, so the two are compared in light with HDR-FLIP. A reference averaged after
//! tone mapping would judge temporal anti-aliasing by a different average at edges of high
//! contrast. Only for scenes without textures: a larger picture reads finer levels of the
//! textures.

use image::Rgba32FImage;

use crate::compare;
use crate::flip::{self, Picture};
use crate::motion::renderer;
use crate::scenes::Scene;

/// Samples along each side of a pixel in the reference.
const SCALE: u32 = 4;
/// Frames that temporal anti-aliasing gathers before it is measured.
const FRAMES: u32 = 64;

/// HDR-FLIP of each way of anti-aliasing against the reference.
pub fn run(scene: &Scene) -> Result<Vec<(&'static str, f32)>, String> {
    let truth = average(&renderer(scene, false, SCALE)?.render_hdr(1)?, SCALE);
    let exposures = compare::exposures(&truth, &vec![true; truth.pixels.len()]);
    let mut results = Vec::new();
    for (name, taa, frames) in [("TAA", true, FRAMES), ("No anti-aliasing", false, 1)] {
        let light = average(&renderer(scene, taa, 1)?.render_hdr(frames)?, 1);
        let seen = flip::hdr(&truth, &light, exposures);
        results.push((name, seen.iter().sum::<f32>() / seen.len().max(1) as f32));
    }
    Ok(results)
}

/// The mean light of each block of `scale` x `scale` pixels.
fn average(image: &Rgba32FImage, scale: u32) -> Picture {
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
