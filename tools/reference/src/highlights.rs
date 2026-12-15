//! Highlights on a bumpy surface that is far away (#759).
//!
//! A panel with a normal map faces the camera and fills the picture. The distance is given as
//! the texels of the normal map along each side of a pixel, so it also says with which of the
//! smaller sizes of the map the panel is drawn. The reference is the same view with many
//! samples for each pixel, all read from the full normal map, with their light averaged: every
//! bump reflects the sun by itself, and the pixel gets the mean.
//!
//! The plan and the results are in `devlog/research/study-normal-spread.md`.

mod bumps;
mod candidates;
mod limits;
mod panel;

pub use limits::{run as compare_candidates, run_engine as check_engine};

use std::path::Path;

use image::Rgba32FImage;

use crate::compare;
use crate::scenes::Part;
use panel::{Panel, Reference};

/// Roughness of the surface, and the steepness of its bumps (root of the mean square of
/// their slope).
const SURFACES: [(f32, f32); 5] = [(0.1, 0.05), (0.1, 0.2), (0.2, 0.1), (0.3, 0.2), (0.5, 0.2)];
/// Texels along each side of a pixel, as a power of two. The first is close by.
const DISTANCES: [i32; 6] = [-2, 0, 1, 2, 3, 4];

/// Where the pictures are saved.
const FOLDER: &str = "target/reference/highlights";

/// How far a picture is from the reference. All but the flicker is the mean of the frames.
struct Row {
    /// All light, as a part of the light of the reference.
    brightness: f32,
    /// The brightest pixel, as a part of that of the reference.
    brightest: f32,
    /// Mean difference of a pixel, as a part of the mean light.
    difference: f32,
    /// Mean HDR-FLIP.
    seen: f32,
}

/// Draws all panels, and prints how far the engine is from the reference: with the roughness
/// of the material, and with a roughness texture that gets the spread of the normal map
/// (ADR-0098, REQ-RND-057).
pub fn run() -> Result<(), String> {
    println!("| Roughness | Slope | Texels | Roughness from | Brightness | Brightest | Difference | FLIP | Flicker | Flicker of the reference | Noise of the reference |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    let folder = Path::new(FOLDER);
    std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
    for_each_panel(|(roughness, slope, distance), panel, reference| {
        let Reference { frames, noise } = reference;
        let drawn = [panel.drawn()?, panel.drawn_with_roughness_texture()?];
        for (drawn, from) in drawn.iter().zip(["material", "texture"]) {
            let file =
                format!("{from}-roughness-{roughness}-slope-{slope}-distance-{distance}.png");
            compare::picture(&frames[0], &drawn[0])
                .save(folder.join(file))
                .map_err(|err| err.to_string())?;
            let row = compared(frames, drawn);
            println!(
                "| {roughness} | {slope} | {} | {from} | {} | {:.3} | {:.3} | {noise:.3} |",
                2.0_f32.powi(distance),
                row.text(),
                flicker(drawn) / mean(frames),
                flicker(frames) / mean(frames),
            );
        }
        Ok(())
    })
}

/// Calls `each` with the roughness, the slope and the distance of every panel, the panel and
/// its reference.
fn for_each_panel(
    mut each: impl FnMut((f32, f32, i32), &Panel, &Reference) -> Result<(), String>,
) -> Result<(), String> {
    for (roughness, slope) in SURFACES {
        for distance in DISTANCES {
            let panel = Panel::new(roughness, slope, distance);
            each((roughness, slope, distance), &panel, &panel.reference()?)?;
        }
    }
    Ok(())
}

impl Row {
    fn text(&self) -> String {
        let Self {
            brightness,
            brightest,
            difference,
            seen,
        } = self;
        format!("{brightness:.2} | {brightest:.2} | {difference:.3} | {seen:.4}")
    }
}

fn compared(truth: &[Rgba32FImage], drawn: &[Rgba32FImage]) -> Row {
    let pairs = || truth.iter().zip(drawn);
    let share = 1.0 / truth.len() as f32;
    let differences: Vec<_> = pairs().map(|(t, d)| compare::difference(t, d)).collect();
    Row {
        brightness: differences.iter().map(|d| d.brightness * share).sum(),
        brightest: pairs()
            .map(|(t, d)| brightest(d) / brightest(t) * share)
            .sum(),
        difference: differences.iter().map(|d| d.mean * share).sum(),
        seen: pairs()
            .map(|(t, d)| compare::seen(Part::Light, t, d) * share)
            .sum(),
    }
}

// The light is white, so one channel says everything.

fn brightest(image: &Rgba32FImage) -> f32 {
    image.pixels().map(|pixel| pixel.0[1]).fold(0.0, f32::max)
}

fn mean(frames: &[Rgba32FImage]) -> f32 {
    let values = || frames.iter().flat_map(|frame| frame.pixels());
    values().map(|pixel| pixel.0[1]).sum::<f32>() / values().count() as f32
}

/// The standard deviation of each pixel over the frames, averaged over the picture.
fn flicker(frames: &[Rgba32FImage]) -> f32 {
    let count = frames.len() as f32;
    let (width, height) = frames[0].dimensions();
    let pixel = |i: u32| {
        let light = |frame: &Rgba32FImage| frame.get_pixel(i % width, i / width).0[1];
        let mean = frames.iter().map(light).sum::<f32>() / count;
        let away = |frame| (light(frame) - mean).powi(2);
        (frames.iter().map(away).sum::<f32>() / count).sqrt()
    };
    (0..width * height).map(pixel).sum::<f32>() / (width * height) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn even(light: f32) -> Rgba32FImage {
        Rgba32FImage::from_pixel(2, 2, image::Rgba([light, light, light, 1.0]))
    }

    #[test]
    fn a_still_picture_does_not_flicker_and_a_changing_one_does() {
        assert_eq!(flicker(&[even(1.0), even(1.0)]), 0.0);
        assert!((flicker(&[even(1.0), even(3.0)]) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn twice_the_light_is_seen_in_all_numbers() {
        let row = compared(&[even(1.0)], &[even(2.0)]);
        assert_eq!((row.brightness, row.brightest), (2.0, 2.0));
        assert!((row.difference - 1.0).abs() < 1e-6 && row.seen > 0.0);
    }
}
