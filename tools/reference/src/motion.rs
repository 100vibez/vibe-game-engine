//! Pictures of a moving camera (#281).
//!
//! The camera follows the first part of the path of `vibe-benchmark sponza`. Every tenth
//! frame is compared, as the picture is shown after tone mapping, with the same view held
//! still until temporal anti-aliasing has gathered all of its samples. So the measure is
//! what motion takes away. The path tracer is not needed for it.
//!
//! A picture drawn larger and made smaller is not used as the reference: it reads finer
//! levels of the textures than any picture at the size of the screen can, so every way
//! of anti-aliasing would look blurred against it.

use image::RgbaImage;
use vibe_engine::math::{Mat4, Quat, Vec3};
use vibe_engine::render::{HeadlessRenderer, TextureSettings};
use vibe_engine::renderer::{AmbientLight, RenderPipelineConfig};

use crate::engine;
use crate::flip::{self, Picture};
use crate::scenes::Scene;

/// The path of `vibe-benchmark sponza`: places and the points they look at.
const PATH: [([f32; 3], [f32; 3]); 4] = [
    ([-8.8, 1.6, -0.9], [0.0, 2.5, 0.0]),
    ([0.0, 1.6, 0.0], [9.0, 3.0, 0.5]),
    ([8.0, 1.6, 3.5], [0.0, 1.6, 4.0]),
    ([-6.0, 7.0, 4.5], [6.0, 5.0, -2.0]),
];
/// Frames of the whole path in the benchmark, which sets the speed of the camera.
const PATH_FRAMES: u32 = 300;
/// Frames at rest first, so that the history of the first measured frame is full.
const STILL_FRAMES: u32 = 32;
/// Frames that move, and how often one of them is measured.
const MOVING_FRAMES: u32 = 120;
const EVERY: u32 = 10;
/// Frames that the reference is held still. Twice what TAA remembers.
const SETTLE_FRAMES: u32 = 64;

/// One way of anti-aliasing, measured over the frames.
pub struct Result {
    pub name: &'static str,
    /// FLIP of each measured frame.
    pub frames: Vec<f32>,
}

impl Result {
    pub fn mean(&self) -> f32 {
        self.frames.iter().sum::<f32>() / self.frames.len().max(1) as f32
    }
    pub fn worst(&self) -> f32 {
        self.frames.iter().copied().fold(0.0, f32::max)
    }
}

/// Measures temporal anti-aliasing and one point per pixel without it. One renderer
/// at a time: each holds all textures of the scene, and three do not fit on a card
/// with 8 GB.
pub fn run(scene: &Scene) -> std::result::Result<Vec<Result>, String> {
    let truths = {
        let mut reference = renderer(scene, true, 1)?;
        let mut truths = Vec::new();
        for frame in measured() {
            let (place, turn) = camera_at(frame);
            reference.move_camera(place, turn);
            truths.push(linear(&reference.render(SETTLE_FRAMES)?));
        }
        truths
    };
    let mut results = Vec::new();
    for (name, taa) in [("TAA", true), ("No anti-aliasing", false)] {
        let mut renderer = renderer(scene, taa, 1)?;
        let mut frames = Vec::new();
        for frame in 0..STILL_FRAMES + MOVING_FRAMES {
            let (place, turn) = camera_at(frame.saturating_sub(STILL_FRAMES));
            renderer.move_camera(place, turn);
            if !measured().any(|f| f == frame.saturating_sub(STILL_FRAMES)) || frame < STILL_FRAMES
            {
                renderer.run(1)?;
                continue;
            }
            let truth = &truths[frames.len()];
            let seen = flip::ldr(truth, &linear(&renderer.render(1)?));
            frames.push(seen.iter().sum::<f32>() / seen.len() as f32);
        }
        results.push(Result { name, frames });
    }
    Ok(results)
}

/// The moving frames that are measured, counted from the first that moves.
fn measured() -> impl Iterator<Item = u32> {
    (0..MOVING_FRAMES).step_by(EVERY as usize)
}

pub(crate) fn renderer(
    scene: &Scene,
    taa: bool,
    scale: u32,
) -> std::result::Result<HeadlessRenderer, String> {
    let mut config = RenderPipelineConfig::default();
    config.debug.uniform_sky = Some(scene.sky);
    config.features.shadows = scene.shadows;
    config.features.taa = taa;
    let [width, height] = scene.size.map(|side| side * scale);
    let textures = TextureSettings::default();
    let mut renderer =
        HeadlessRenderer::with_textures(engine::document(scene), config, &textures, width, height)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    Ok(renderer)
}

/// Place and turn of the camera after a number of moving frames.
fn camera_at(frame: u32) -> (Vec3, Quat) {
    let part = frame as f32 / PATH_FRAMES as f32;
    let place = part * (PATH.len() - 1) as f32;
    let index = (place as usize).min(PATH.len() - 2);
    let between = place - index as f32;
    let (from, to) = (PATH[index], PATH[index + 1]);
    let eye = Vec3::from(from.0).lerp(Vec3::from(to.0), between);
    let target = Vec3::from(from.1).lerp(Vec3::from(to.1), between);
    let view = Mat4::look_at_rh(eye, target, Vec3::Y);
    (eye, Quat::from_mat4(&view.inverse()))
}

/// A shown picture as linear values from 0 to 1.
fn linear(image: &RgbaImage) -> Picture {
    let pixels = image
        .pixels()
        .map(|p| [0, 1, 2].map(|c| to_linear(p.0[c])))
        .collect();
    Picture {
        width: image.width() as usize,
        pixels,
    }
}

fn to_linear(value: u8) -> f32 {
    let v = f32::from(value) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_starts_and_ends_at_its_places() {
        let (start, _) = camera_at(0);
        let (end, _) = camera_at(PATH_FRAMES);
        assert!(start.distance(Vec3::from(PATH[0].0)) < 1e-5);
        assert!(end.distance(Vec3::from(PATH[3].0)) < 1e-5);
    }
}
