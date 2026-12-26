//! Things thinner than a pixel under temporal smoothing: they do not flicker, and changed light
//! still reaches them (REQ-RND-021, criteria 9 and 10, ADR-0186).

use crate::common::*;
use crate::gpu_driver;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Bloom, DirectionalLight, RenderConfig, Smoothing, SAMPLE_PLACES};

const WIDTH: u32 = 480;
const HEIGHT: u32 = 270;
/// Frames until the picture has settled: ten rounds of the sample places.
const SETTLED: u32 = 10 * ROUND;
const ROUND: u32 = SAMPLE_PLACES;

/// Bright wires of about half a pixel over dark ground.
fn wires() -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 6.0, 12.0), Vec3::ZERO);
    let sun = DirectionalLight::new(Vec3::new(-0.3, -1.0, -0.2).normalize(), Vec3::ONE);
    scene.sun(sun.with_intensity(3.0));
    let ground = Vec3::new(30.0, 1.0, 30.0);
    scene.cube(Vec3::NEG_Y * 0.55, ground, matte(0.15, 0.15, 0.15));
    for wire in 0..18 {
        let place = Vec3::new(-5.4 + wire as f32 * 0.62, 0.04, 0.0);
        let size = Vec3::new(0.024, 0.024, 8.0);
        scene.cube(place, size, matte(0.95, 0.95, 0.95));
    }
    scene
}

fn shine(renderer: &mut HeadlessRenderer, sun: f32) {
    let world = renderer.world_mut();
    for mut light in world.query::<&mut DirectionalLight>().iter_mut(world) {
        light.intensity = sun;
    }
}

/// A renderer of the wires that has settled under a sun of this strength.
fn settled(sun: f32) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig::default();
    config.bloom = Bloom::None;
    config.smoothing = Smoothing::Temporal;
    config.debug.uniform_sky = Some(0.2);
    let scene = wires();
    let new = || HeadlessRenderer::new(scene.doc.clone(), config.clone(), WIDTH, HEIGHT);
    let mut renderer = gpu_driver::open(new)?;
    shine(&mut renderer, sun);
    renderer.run(SETTLED).expect("frames should render");
    Some(renderer)
}

/// The green values of the next frame, from 0 to 255.
fn next(renderer: &mut HeadlessRenderer) -> Vec<f32> {
    let picture = renderer.render(1).expect("frame should render");
    picture
        .pixels()
        .map(|pixel| f32::from(pixel.0[1]))
        .collect()
}

/// The mean of a round of frames.
fn calm(renderer: &mut HeadlessRenderer) -> Vec<f32> {
    let mut mean = vec![0.0; (WIDTH * HEIGHT) as usize];
    for _ in 0..ROUND {
        for (mean, value) in mean.iter_mut().zip(next(renderer)) {
            *mean += value / ROUND as f32;
        }
    }
    mean
}

/// The pixels at a thin edge: those beside which the picture has another brightness.
fn edges(picture: &[f32]) -> Vec<usize> {
    let width = WIDTH as usize;
    let beside = |i: usize| {
        (picture[i - 1] - picture[i + 1])
            .abs()
            .max((picture[i] - picture[i + 1]).abs())
    };
    (0..picture.len())
        .filter(|i| (1..width - 1).contains(&(i % width)) && beside(*i) > 12.0)
        .collect()
}

/// The mean difference of two pictures at some pixels.
fn apart(a: &[f32], b: &[f32], pixels: &[usize]) -> f32 {
    let sum: f32 = pixels.iter().map(|&i| (a[i] - b[i]).abs()).sum();
    sum / pixels.len() as f32
}

// REQ-RND-021, criterion 9
#[test]
fn req_rnd_021_wires_thinner_than_a_pixel_flicker_little() {
    let mut renderer = require_gpu!(settled(3.0));
    let edges = edges(&calm(&mut renderer));
    assert!(edges.len() > 1000, "{} pixels at the wires", edges.len());
    let mut before = next(&mut renderer);
    let mut step = 0.0;
    for _ in 0..ROUND {
        let now = next(&mut renderer);
        step += apart(&now, &before, &edges) / ROUND as f32;
        before = now;
    }
    assert!(step < 1.2, "a pixel changes by {step} of 255 in a frame");
}

// REQ-RND-021, criterion 10
#[test]
fn req_rnd_021_changed_light_reaches_wires_thinner_than_a_pixel() {
    let edges = edges(&calm(&mut require_gpu!(settled(3.0))));
    for (from, to) in [(3.0, 0.3), (0.3, 3.0)] {
        let goal = calm(&mut settled(to).expect("a GPU"));
        let mut renderer = settled(from).expect("a GPU");
        shine(&mut renderer, to);
        let off: Vec<f32> = (0..64)
            .map(|_| apart(&next(&mut renderer), &goal, &edges))
            .collect();
        let (early, late) = (off[3], off[63]);
        assert!(early < 38.0, "{from} to {to}: {early} off after 4 frames");
        assert!(late < 4.0, "{from} to {to}: {late} off after 64 frames");
    }
}
