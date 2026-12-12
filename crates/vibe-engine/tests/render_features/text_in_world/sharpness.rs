//! Sharp from near, and steady from far (REQ-TEXT-006, criterion 3).

use super::stage::*;
use crate::common::*;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::Smoothing;

/// The pixels of a row that are between a tenth and nine tenths covered, and how often the row
/// goes from covered to not covered or back.
fn edges(line: impl Iterator<Item = f32>) -> (usize, usize) {
    let (mut partly, mut crossed, mut inside) = (0, 0, false);
    for light in line {
        partly += usize::from((0.1..0.9).contains(&light));
        if (light > 0.5) != inside {
            inside = !inside;
            crossed += 1;
        }
    }
    (partly, crossed)
}

#[test]
fn req_text_006_3_edges_are_sharp_from_near() {
    for (smoothed, frames, limit) in [(Smoothing::None, 1, 1.2), (Smoothing::Temporal, 32, 1.6)] {
        let mut stage = require_gpu!(Stage::new(&smoothing(smoothed)));
        // The straight strokes of these letters are 40 pixels wide, 8 times as many as the
        // distance field has texels for them. They are tilted a little, so that their edges are
        // at every place between two pixels.
        let tilted = Transform::default().with_rotation(Quat::from_rotation_z(0.1));
        stage.add(white("HLE", 11.0), tilted);
        stage.renderer.run(frames).expect("frames should render");
        stage.save(&format!("near_{}", frames > 1));
        let light = stage.light();
        let (mut partly, mut crossed) = (0, 0);
        for y in 0..HEIGHT {
            let (a, b) = edges((0..WIDTH).map(|x| light.0.get_pixel(x, y).0[1]));
            (partly, crossed) = (partly + a, crossed + b);
        }
        let width = partly as f32 / crossed as f32;
        println!("{width} pixels in each of {crossed} edges");
        // An edge that goes evenly from covered to not covered over one pixel gives 0.8.
        // Temporal anti-aliasing mixes the pixels around each.
        assert!(crossed > 1000, "the letters have {crossed} edges");
        assert!(width < limit, "an edge is {width} pixels wide");
    }
}

/// How far the camera is from the small text.
const FAR: f32 = 50.0;
/// The frames in which the camera moves.
const FRAMES: usize = 16;

/// The places of the camera. In each frame, the text moves by a part of a pixel.
fn eyes() -> Vec<Vec3> {
    let step = 0.23 / pixels_at(FAR);
    let eye = |frame: usize| Vec3::new(frame as f32 * step, frame as f32 * step * 0.7, FAR);
    (0..FRAMES).map(eye).collect()
}

/// A text of two lines with letters of this size in pixels, turned to the side by an angle.
fn small(pixels: f32, turned: f32) -> (TextInWorld, Transform) {
    let text = white(
        "Far away, 48 letters\nof a text in the world",
        pixels / pixels_at(FAR),
    );
    let rotation = Quat::from_rotation_y(turned);
    (text, Transform::default().with_rotation(rotation))
}

/// The light of blocks of 4x4 pixels around each pixel. It shows how bright the letters are,
/// and not how soft.
fn blurred(light: &[f32]) -> Vec<f32> {
    let (width, height) = (WIDTH as usize, HEIGHT as usize);
    let mut sums = Vec::with_capacity(light.len());
    for y in 0..height - 3 {
        for x in 0..width - 3 {
            let rows = (y..y + 4).map(|y| y * width + x);
            sums.push(rows.map(|at| light[at..at + 4].iter().sum::<f32>()).sum());
        }
    }
    sums
}

/// The same pictures from 16 times as many pixels.
fn references(stage: &Stage, text: &(TextInWorld, Transform)) -> Vec<Vec<f32>> {
    const TIMES: u32 = 4;
    let mut config = smoothing(Smoothing::None);
    config.debug.uniform_sky = Some(0.0);
    let (doc, size) = (stage.scene.doc.clone(), (WIDTH * TIMES, HEIGHT * TIMES));
    let mut large = HeadlessRenderer::new(doc, config, size.0, size.1).expect("there is a GPU");
    large.world_mut().spawn(text.clone());
    let mut picture = |eye: Vec3| {
        large.move_camera(eye, Quat::IDENTITY);
        let light = large.render_hdr(1).expect("a frame should render");
        let pixel = |index: u32| {
            let (x, y) = (index % WIDTH * TIMES, index / WIDTH * TIMES);
            let samples = (0..TIMES * TIMES).map(|i| light.get_pixel(x + i % TIMES, y + i / TIMES));
            samples.map(|sample| sample.0[1]).sum::<f32>() / (TIMES * TIMES) as f32
        };
        (0..WIDTH * HEIGHT).map(pixel).collect()
    };
    eyes().into_iter().map(&mut picture).collect()
}

/// How much the light of the letters changes from frame to frame without a reason, as a part
/// of the change that there is because the letters move.
fn flicker(stage: &mut Stage, references: &[Vec<f32>]) -> f32 {
    let eyes = eyes();
    stage.renderer.move_camera(eyes[0], Quat::IDENTITY);
    stage.renderer.run(32).expect("frames should render");
    let (mut before, mut changed, mut moved) = (None::<(Vec<f32>, Vec<f32>)>, 0.0, 0.0);
    let change = |a: &[f32], b: &[f32]| -> f32 {
        let pairs = a.iter().zip(b);
        pairs.map(|(a, b)| (a - b).abs()).sum()
    };
    for (eye, reference) in eyes.into_iter().zip(references) {
        stage.renderer.move_camera(eye, Quat::IDENTITY);
        let light = blurred(&stage.light().green().collect::<Vec<_>>());
        let reference = blurred(reference);
        let wrong: Vec<f32> = light.iter().zip(&reference).map(|(a, b)| a - b).collect();
        if let Some((wrong_before, reference_before)) = before {
            changed += change(&wrong, &wrong_before);
            moved += change(&reference, &reference_before);
        }
        before = Some((wrong, reference));
    }
    changed / moved
}

/// Measured: 0.01 to 0.15 with several samples in each pixel, and 0.33 to 1.9 with one.
#[test]
fn req_text_006_3_small_text_does_not_flicker_when_the_camera_moves() {
    for (pixels, turned) in [(5.0, 0.0), (8.0, 0.0), (12.0, 0.0), (8.0, 1.2)] {
        let text = small(pixels, turned);
        let mut stage = require_gpu!(Stage::new(&smoothing(Smoothing::None)));
        let references = references(&stage, &text);
        stage.add(text.0, text.1);
        let flicker = flicker(&mut stage, &references);
        println!("{pixels} pixels, turned by {turned}: {flicker}");
        assert!(
            flicker < 0.2,
            "{pixels} pixels, turned by {turned}: {flicker}"
        );
    }
}

/// Temporal anti-aliasing takes its samples at other places in every frame, so nothing that
/// moves is as steady as without it. Text is steadier than bars as thin as its strokes: 0.64
/// and 0.99 were measured.
#[test]
fn req_text_006_3_with_temporal_smoothing_small_text_is_steadier_than_thin_objects() {
    let config = smoothing(Smoothing::Temporal);
    let text = small(8.0, 0.0);
    let mut stage = require_gpu!(Stage::new(&config));
    let exact = references(&stage, &text);
    stage.add(text.0, text.1);
    let of_text = flicker(&mut stage, &exact);

    let pixel = 1.0 / pixels_at(FAR);
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, FAR), Vec3::ZERO);
    for index in -20..20 {
        let place = Vec3::new(index as f32 * 5.0 * pixel, 0.0, 0.0);
        let size = Vec3::new(pixel, 12.0 * pixel, 0.1);
        scene.cube(place, size, glowing(Vec3::ONE, 1.0));
    }
    let mut stage = Stage::of(scene, &config).expect("there is a GPU");
    let exact = references(&stage, &small(0.0, 0.0));
    let of_bars = flicker(&mut stage, &exact);
    println!("text {of_text}, bars {of_bars}");
    assert!(of_text < of_bars * 0.8, "text {of_text}, bars {of_bars}");
}
