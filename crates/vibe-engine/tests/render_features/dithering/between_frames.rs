//! What the pattern that stays adds between frames where the picture itself changes a little:
//! the glow of small lamps under temporal smoothing (REQ-RND-108, criterion 12).

use image::RgbaImage;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    Bloom, BloomSettings, DirectionalLight, Dithering, RenderConfig, Smoothing, Tonemapping,
};

use crate::common::*;
use crate::gpu_driver;

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;
/// How far the camera is from the lamps, in metres.
const DISTANCE: f32 = 20.0;
/// The columns of the lamps, in pixels from the middle of the picture: between the pixels, so
/// that the samples of a frame hit them differently and their glow changes a little.
const LAMPS: [f32; 4] = [-300.3, -100.6, 99.8, 300.4];
/// The widths of the lamps in pixels: the smallest change the most from frame to frame.
const WIDTHS: [f32; 4] = [2.8, 2.0, 1.4, 1.0];
/// The row of the lamps, in pixels above the middle.
const ROW: f32 = 3.3;
/// The side of the parts of the picture whose means are compared.
const PART: u32 = 8;
/// The frames that are compared, each with the one before it.
const FRAMES: usize = 64;

/// The size of a pixel at the lamps, in metres.
fn pixel() -> f32 {
    2.0 * DISTANCE * 30f32.to_radians().tan() / HEIGHT as f32
}

/// Four flat lamps, a hundred times white, before a black sky.
fn lamps() -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    for (column, width) in LAMPS.into_iter().zip(WIDTHS) {
        let size = Vec3::new(width * pixel(), width * pixel(), 0.001);
        let place = Vec3::new(column, ROW, 0.0) * pixel();
        scene.cube(place, size, glowing(Vec3::ONE, 100.0));
    }
    scene
}

fn renderer(noise: Dithering) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    config.tonemapping = Tonemapping::None;
    config.bloom = Bloom::Glow(BloomSettings::default());
    config.smoothing = Smoothing::Temporal;
    config.output.dithering = noise;
    let new = || HeadlessRenderer::new(lamps().doc, config.clone(), WIDTH, HEIGHT);
    gpu_driver::open(new)
}

/// The mean of the green values in each part of the picture that has no lamp in or beside it.
fn parts(picture: &RgbaImage) -> Vec<f32> {
    let row = HEIGHT as f32 / 2.0 - ROW;
    let far = |x: u32, y: u32| {
        let (x, y) = (x as f32 + PART as f32 / 2.0, y as f32 + PART as f32 / 2.0);
        let aside = |column: &f32| (x - WIDTH as f32 / 2.0 - column).abs();
        LAMPS
            .iter()
            .all(|column| aside(column).max((y - row).abs()) > PART as f32)
    };
    let corners =
        (0..HEIGHT / PART).flat_map(|y| (0..WIDTH / PART).map(move |x| (x * PART, y * PART)));
    let mean = |(x, y): (u32, u32)| {
        let pixels = (0..PART * PART).map(|i| picture.get_pixel(x + i % PART, y + i / PART).0[1]);
        pixels.map(f32::from).sum::<f32>() / (PART * PART) as f32
    };
    corners.filter(|(x, y)| far(*x, *y)).map(mean).collect()
}

/// How much a part changes from one frame to the next with `noise`, in steps of 8 bits: the
/// mean over the parts and the frames, and the largest change; and the parts of the last
/// frame. Nothing without a GPU.
fn changes(noise: Dithering) -> Option<(f32, f32, Vec<f32>)> {
    let mut renderer = renderer(noise)?;
    renderer.run(64).expect("frames should render");
    let mut picture = || parts(&renderer.render(1).expect("frame should render"));
    let mut before = picture();
    let (mut sum, mut count, mut most) = (0.0_f64, 0_usize, 0.0_f32);
    for _ in 0..FRAMES {
        let now = picture();
        for (a, b) in before.iter().zip(&now) {
            sum += f64::from((a - b).abs());
            most = most.max((a - b).abs());
        }
        count += now.len();
        before = now;
    }
    Some(((sum / count as f64) as f32, most, before))
}

// REQ-RND-108, criterion 12
#[test]
fn req_rnd_108_the_still_pattern_adds_no_change_between_frames_to_a_glow_that_changes() {
    let (plain_mean, plain_most, plain) = require_gpu!(changes(Dithering::Off));
    assert!(
        plain_mean > 0.0003 && plain_most > 0.25,
        "the glow itself changes between frames: {plain_mean}, {plain_most}"
    );
    let (mean, most, still) = changes(Dithering::Still).expect("a GPU");
    // The pattern is on: where plain rounding gives every pixel of a part of the glow the same
    // step, the pattern gives some of them the next one.
    let other = plain.iter().zip(&still).filter(|(a, b)| a != b).count();
    assert!(
        other > plain.len() / 100,
        "{other} of {} parts",
        plain.len()
    );
    assert!(
        mean <= plain_mean * 1.1,
        "the mean change of a part: {mean} with the pattern that stays, {plain_mean} without"
    );
    assert!(
        most <= plain_most + 0.1,
        "the largest change of a part: {most} with the pattern that stays, {plain_most} without"
    );
    // The measure sees a pattern that does change.
    let (new, ..) = changes(Dithering::NewEachFrame).expect("a GPU");
    assert!(new > plain_mean * 2.0, "with a new pattern {new}");
}
