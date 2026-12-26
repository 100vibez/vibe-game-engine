//! Things thinner than a pixel under temporal smoothing: they do not flicker, and changed light
//! still reaches them (REQ-RND-021, criteria 9 and 10, ADR-0186).

use crate::common::*;
use crate::gpu_driver;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    Bloom, DirectionalLight, RenderConfig, SceneSmoothing, Smoothing, Tonemapping, SAMPLE_PLACES,
};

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
    settled_with(sun, true)
}

/// The same in a project that keeps thin things calm, or not.
fn settled_with(sun: f32, keep_thin_things: bool) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig::default();
    config.bloom = Bloom::None;
    config.smoothing = Smoothing::Temporal;
    config.keep_thin_things = keep_thin_things;
    config.debug.uniform_sky = Some(0.2);
    let scene = wires();
    let new = || HeadlessRenderer::new(scene.doc.clone(), config.clone(), WIDTH, HEIGHT);
    let mut renderer = gpu_driver::open(new)?;
    shine(&mut renderer, sun);
    renderer.run(SETTLED).expect("frames should render");
    Some(renderer)
}

/// How much a pixel at the wires changes from one frame to the next, as the mean over a round.
fn flicker(renderer: &mut HeadlessRenderer) -> f32 {
    let edges = edges(&calm(renderer));
    assert!(edges.len() > 1000, "{} pixels at the wires", edges.len());
    let mut before = next(renderer);
    let mut step = 0.0;
    for _ in 0..ROUND {
        let now = next(renderer);
        step += apart(&now, &before, &edges) / ROUND as f32;
        before = now;
    }
    step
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
    let step = flicker(&mut renderer);
    assert!(step < 1.2, "a pixel changes by {step} of 255 in a frame");
}

// REQ-RND-021, criterion 12: the scene comes before the project, and a scene that says nothing leaves
// it to the project.
#[test]
fn req_rnd_021_a_scene_or_a_project_can_let_go_of_thin_things() {
    let mut keeping = require_gpu!(settled(3.0));
    let mut letting_go = settled_with(3.0, false).expect("a GPU");
    let mut with = |project: bool, scene: Option<bool>| {
        let renderer = if project {
            &mut keeping
        } else {
            &mut letting_go
        };
        let world = renderer.world_mut();
        world.remove_resource::<SceneSmoothing>();
        if let Some(keep_thin_things) = scene {
            world.insert_resource(SceneSmoothing { keep_thin_things });
        }
        renderer.run(SETTLED).expect("frames should render");
        flicker(renderer)
    };
    for (project, scene, keeps) in [
        (true, Some(false), false),
        (false, None, false),
        (false, Some(true), true),
        (true, None, true),
    ] {
        let step = with(project, scene);
        assert_eq!(step < 1.2, keeps, "{project}, {scene:?}: {step} of 255");
    }
}

/// How far pixels are from where they settle: the mean, and what 95 of 100 are below.
fn off(picture: &[f32], goal: &[f32], pixels: &[usize]) -> (f32, f32) {
    let mut off: Vec<f32> = pixels
        .iter()
        .map(|&i| (picture[i] - goal[i]).abs())
        .collect();
    off.sort_by(f32::total_cmp);
    let mean = off.iter().sum::<f32>() / off.len() as f32;
    (mean, off[off.len() * 95 / 100])
}

// REQ-RND-021, criterion 10, from three places in a round.
#[test]
fn req_rnd_021_changed_light_reaches_wires_thinner_than_a_pixel() {
    let edges = edges(&calm(&mut require_gpu!(settled(3.0))));
    for (from, to) in [(3.0, 0.3), (0.3, 3.0)] {
        let goal = calm(&mut settled(to).expect("a GPU"));
        for start in [0, 5, 11] {
            let mut renderer = settled(from).expect("a GPU");
            renderer.run(start).expect("frames should render");
            shine(&mut renderer, to);
            let after: Vec<(f32, f32)> = (0..128)
                .map(|_| off(&next(&mut renderer), &goal, &edges))
                .collect();
            let (early, late) = (after[3].0, after[63].0);
            let (mean, most) = off(&calm(&mut renderer), &goal, &edges);
            let name = format!("{from} to {to}, start {start}");
            println!("{name}: {early} off after 4 frames, {late} after 64, then {mean}, {most}");
            assert!(early < 38.0, "{name}: {early} off after 4 frames");
            assert!(late < 4.0, "{name}: {late} off after 64 frames");
            // A single frame at rest is up to 3 of 255 off at 5 of 100 pixels: a round is not.
            assert!(mean < 1.0, "{name}: {mean} off after 128 frames");
            assert!(most < 3.0, "{name}: 5 of 100 pixels are {most} off");
        }
    }
}

/// A lamp of one pixel, exactly on a pixel, of 0.8 of white before a ground of 0.1.
fn small_lamp() -> Option<HeadlessRenderer> {
    const DISTANCE: f32 = 20.0;
    let pixel = 2.0 * DISTANCE * 30f32.to_radians().tan() / HEIGHT as f32;
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    // The middle of the picture is a corner of four pixels.
    let place = Vec3::new(0.5, -0.5, 0.0) * pixel;
    scene.cube(
        place,
        Vec3::new(pixel, pixel, 0.001),
        glowing(Vec3::ONE, 0.8),
    );
    let wide = Vec3::new(
        2.0 * WIDTH as f32 * pixel,
        2.0 * HEIGHT as f32 * pixel,
        0.001,
    );
    scene.cube(Vec3::NEG_Z * 0.05, wide, glowing(Vec3::ONE, 0.1));
    let mut config = RenderConfig::default();
    config.bloom = Bloom::None;
    config.smoothing = Smoothing::Temporal;
    config.tonemapping = Tonemapping::None;
    config.debug.uniform_sky = Some(0.0);
    gpu_driver::open(|| HeadlessRenderer::new(scene.doc.clone(), config.clone(), WIDTH, HEIGHT))
}

// REQ-RND-021, criterion 9: what makes thin things calm does not make the middle of a small lamp less
// calm. Its history only touches the limits, so no sample has missed it (ADR-0186).
#[test]
fn req_rnd_021_the_middle_of_a_small_lamp_stays_calm() {
    let mut renderer = require_gpu!(small_lamp());
    renderer.run(2 * SETTLED).expect("frames should render");
    let mut light = || {
        let picture = renderer.render_hdr(1).expect("frame should render");
        let light = picture.get_pixel(WIDTH / 2, HEIGHT / 2).0[1];
        255.0 * light.min(1.0).powf(1.0 / 2.2)
    };
    let mut before = light();
    assert!(before > 150.0, "the lamp has a brightness of {before}");
    let mut step = 0.0;
    for _ in 0..SETTLED {
        let now = light();
        step += (now - before).abs() / SETTLED as f32;
        before = now;
    }
    assert!(step < 0.8, "the lamp changes by {step} of 255 in a frame");
}
