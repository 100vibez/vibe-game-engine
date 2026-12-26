//! The light that small lamps give to bloom under temporal smoothing (REQ-RND-103, ADR-0182).

use crate::before_rounding::{step, BeforeRounding};
use crate::common::*;
use crate::gpu_driver;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    Bloom, BloomSettings, DirectionalLight, RenderConfig, Smoothing, Tonemapping, SAMPLE_PLACES,
};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;
/// How far the camera is from the lamps, in metres.
const DISTANCE: f32 = 20.0;
/// The widths of the lamps in pixels, from the left to the right.
const LAMPS: [f32; 4] = [2.8, 2.0, 1.4, 1.0];
/// Lamps that the samples of some frames miss.
const TINY: [f32; 4] = [0.8, 0.7, 0.6, 0.5];
/// How many times brighter than white they are.
const LIGHT: f32 = 100.0;

/// The size of a pixel at the lamps, in metres.
fn pixel() -> f32 {
    2.0 * DISTANCE * 30f32.to_radians().tan() / HEIGHT as f32
}

/// Where a lamp is: between the pixels, so that the samples of a frame can miss it.
fn place(lamp: usize) -> Vec3 {
    let column = [-300.3, -100.6, 99.8, 300.4][lamp];
    Vec3::new(column, 3.3, 0.0) * pixel()
}

fn scene(lamps: [f32; 4]) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    for (lamp, width) in lamps.iter().enumerate() {
        // Flat: the sides of a cube would add to its light.
        let size = Vec3::new(width * pixel(), width * pixel(), 0.001);
        scene.cube(place(lamp), size, glowing(Vec3::ONE, LIGHT));
    }
    scene
}

fn renderer() -> Option<HeadlessRenderer> {
    renderer_with(Bloom::None, Smoothing::Temporal)
}

fn renderer_with(bloom: Bloom, smoothing: Smoothing) -> Option<HeadlessRenderer> {
    renderer_of(config(bloom, smoothing))
}

fn config(bloom: Bloom, smoothing: Smoothing) -> RenderConfig {
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    config.tonemapping = Tonemapping::None;
    config.bloom = bloom;
    config.smoothing = smoothing;
    config
}

fn renderer_of(config: RenderConfig) -> Option<HeadlessRenderer> {
    renderer_with_lamps(LAMPS, config)
}

fn renderer_with_lamps(lamps: [f32; 4], config: RenderConfig) -> Option<HeadlessRenderer> {
    let new = || HeadlessRenderer::new(scene(lamps).doc, config.clone(), WIDTH, HEIGHT);
    gpu_driver::open(new)
}

/// The light that bloom gets from the columns `from..to` of a picture, in
/// pixels of the light of a lamp.
fn light(picture: &image::Rgba32FImage, columns: std::ops::Range<i32>) -> f32 {
    let columns = columns.start.max(0) as u32..columns.end.min(WIDTH as i32) as u32;
    let rows = HEIGHT / 2 - 20..HEIGHT / 2 + 20;
    let pixels = rows.flat_map(|y| columns.clone().map(move |x| (x, y)));
    let of_pixel = |(x, y)| {
        let [_, green, _, more] = picture.get_pixel(x, y).0;
        green + more
    };
    pixels.map(of_pixel).sum::<f32>() / LIGHT
}

/// The part of its light that each lamp gives to bloom, with the camera turned to the right by
/// `angle`. A flat thing that comes nearer to the edge of the picture gets larger in it.
fn parts(picture: &image::Rgba32FImage, angle: f32) -> [f32; 4] {
    parts_of(LAMPS, picture, angle)
}

fn parts_of(lamps: [f32; 4], picture: &image::Rgba32FImage, angle: f32) -> [f32; 4] {
    let pixels = DISTANCE / pixel();
    std::array::from_fn(|lamp| {
        let aside = place(lamp).x / DISTANCE;
        let depth = angle.cos() + aside * angle.sin();
        let column = (aside * angle.cos() - angle.sin()) / depth * pixels;
        let column = (WIDTH as f32 / 2.0 + column) as i32;
        light(picture, column - 12..column + 13) / lamps[lamp].powi(2) * depth.powi(3)
    })
}

/// The mean of 24 frames for each lamp.
fn mean(frames: &[[f32; 4]; 24]) -> [f32; 4] {
    std::array::from_fn(|lamp| frames.iter().map(|parts| parts[lamp]).sum::<f32>() / 24.0)
}

// REQ-RND-103, criterion 1
#[test]
fn req_rnd_103_still_lamps_give_bloom_all_their_light() {
    let mut renderer = require_gpu!(renderer());
    renderer.run(64).expect("frames should render");
    let mut picture = || renderer.render_hdr(1).expect("frame should render");
    let frames = std::array::from_fn(|_| parts(&picture(), 0.0));
    for (mean, width) in mean(&frames).into_iter().zip(LAMPS) {
        assert!(
            (0.9..1.1).contains(&mean),
            "a lamp of {width} pixels gives {mean} of its light"
        );
    }
}

/// The side of the parts of the picture that are compared.
const PART: u32 = 8;

/// The mean of `green` in each part of the picture that has no lamp in or beside it.
fn glow(green: impl Fn(u32, u32) -> f32) -> Vec<f32> {
    let row = HEIGHT as f32 / 2.0 - place(0).y / pixel();
    let far = |x: u32, y: u32| {
        let middle = (x as f32 + PART as f32 / 2.0, y as f32 + PART as f32 / 2.0);
        (0..4).all(|lamp| {
            let column = WIDTH as f32 / 2.0 + place(lamp).x / pixel();
            (middle.0 - column).abs().max((middle.1 - row).abs()) > PART as f32
        })
    };
    let corners =
        (0..HEIGHT / PART).flat_map(|y| (0..WIDTH / PART).map(move |x| (x * PART, y * PART)));
    let mean = |(x, y): (u32, u32)| {
        let pixels = (0..PART * PART).map(|i| green(x + i % PART, y + i / PART));
        pixels.sum::<f32>() / (PART * PART) as f32
    };
    corners.filter(|(x, y)| far(*x, *y)).map(mean).collect()
}

/// The largest change of a part from one picture to the next.
fn change(before: &[f32], now: &[f32]) -> f32 {
    let steps = before.iter().zip(now).map(|(a, b)| (a - b).abs());
    steps.fold(0.0, f32::max)
}

// REQ-RND-103, criterion 2
#[test]
fn req_rnd_103_the_glow_of_still_lamps_does_not_flicker() {
    let config = config(Bloom::Glow(BloomSettings::default()), Smoothing::Temporal);
    // The glow is measured as light, before the picture is rounded to the steps of the display
    // (#1516). It changes by 0.42 to 0.47 of a step in its worst part, which is beside a lamp.
    // Rounded, the same part reads 0.38 to 0.59 by where its light stands between two steps,
    // so the rounded picture is only printed here. What the noise before the rounding may add
    // between frames has its own limit (REQ-RND-108, criterion 12).
    let kept = BeforeRounding::new();
    let mut renderer = require_gpu!(renderer_of(kept.added_to(&config)));
    renderer.run(64).expect("frames should render");
    let mut pictures = || {
        let rounded = renderer.render(1).expect("frame should render");
        let light = kept.light();
        let at = |x: u32, y: u32| (y * WIDTH + x) as usize * 4 + 1;
        let light = glow(|x, y| step(light[at(x, y)]));
        (light, glow(|x, y| f32::from(rounded.get_pixel(x, y).0[1])))
    };
    let mut before = pictures();
    let brightest = before.0.iter().copied().fold(0.0, f32::max);
    assert!(brightest > 5.0, "there is a glow: {brightest}");
    let (mut most, mut rounded) = ([0.0_f32; 4], [0.0_f32; 4]);
    for frame in 0..4 * SAMPLE_PLACES as usize {
        let now = pictures();
        let span = frame / SAMPLE_PLACES as usize;
        most[span] = most[span].max(change(&before.0, &now.0));
        rounded[span] = rounded[span].max(change(&before.1, &now.1));
        before = now;
    }
    println!("largest change of a part in four spans of frames, of 255: {most:?}");
    println!("the same in the rounded picture: {rounded:?}");
    let most = most.into_iter().fold(0.0, f32::max);
    assert!(most <= 0.5, "a part of the glow jumps by {most} of 255");
}

/// What each lamp gives to bloom in 24 frames of a turn, which starts after `still` frames.
fn turning(still: u32) -> Option<[[f32; 4]; 24]> {
    let mut renderer = renderer()?;
    renderer.run(still).expect("frames should render");
    let eye = Vec3::new(0.0, 0.0, DISTANCE);
    let mut frame = 0;
    let mut picture = || {
        frame += 1;
        let angle = frame as f32 * 0.0028;
        renderer.move_camera(eye, Quat::from_rotation_y(-angle));
        let picture = renderer.render_hdr(1).expect("frame should render");
        parts(&picture, angle)
    };
    for _ in 0..32 {
        picture();
    }
    Some(std::array::from_fn(|_| picture()))
}

// REQ-RND-103, criterion 3
#[test]
fn req_rnd_103_lamps_keep_their_light_while_the_camera_turns() {
    // Where the samples of a frame are decides much for a lamp of a pixel, so the turn starts at
    // four of their places.
    let mut turns = Vec::new();
    for still in [64, 65, 66, 67] {
        let frames = require_gpu!(turning(still));
        turns.push((mean(&frames), frames));
    }
    for (lamp, width) in LAMPS.into_iter().enumerate() {
        let mean = turns.iter().map(|(mean, _)| mean[lamp]).sum::<f32>() / 4.0;
        assert!(
            (0.9..1.1).contains(&mean),
            "a lamp of {width} pixels gives {mean} of its light"
        );
        for part in turns.iter().flat_map(|(_, frames)| frames.map(|f| f[lamp])) {
            assert!(
                (0.6..1.4).contains(&part),
                "a lamp of {width} pixels gives {part} of its light in one frame"
            );
        }
    }
}

/// Sets how bright all lamps are.
fn shine(renderer: &mut HeadlessRenderer, light: f32) {
    let world = renderer.world_mut();
    for mut material in world.query::<&mut Material>().iter_mut(world) {
        material.emissive_intensity = light;
    }
}

// REQ-RND-103, criterion 4
#[test]
fn req_rnd_103_a_lamp_that_goes_out_is_gone_in_the_next_frame() {
    let mut renderer = require_gpu!(renderer());
    renderer.run(64).expect("frames should render");
    // The first time, and after it was dark and on again: the dark frames must not teach a pixel
    // that the lamp can be missed.
    for dark in [80, 83, 86, 0] {
        shine(&mut renderer, 0.0);
        let picture = renderer.render_hdr(1).expect("frame should render");
        for (part, width) in parts(&picture, 0.0).into_iter().zip(LAMPS) {
            assert!(
                part.abs() < 0.01,
                "{part} of a lamp of {width} pixels is left, {dark} dark frames follow"
            );
        }
        renderer.run(dark).expect("frames should render");
        shine(&mut renderer, LIGHT);
        renderer.run(97).expect("frames should render");
    }
}

// REQ-RND-103, criterion 5
#[test]
fn req_rnd_103_a_lamp_that_is_turned_on_glows_at_least_as_the_picture_shows_it() {
    let mut renderer = require_gpu!(renderer());
    shine(&mut renderer, 0.0);
    renderer.run(64).expect("frames should render");
    shine(&mut renderer, LIGHT);
    for frame in 0..SAMPLE_PLACES {
        let picture = renderer.render_hdr(1).expect("frame should render");
        // Below 2 % of the brightness, the difference is noise and not kept.
        let less = picture.pixels().filter(|pixel| pixel.0[3] < 0.0).count();
        assert_eq!(
            less, 0,
            "pixels that glow less than they show in frame {frame}"
        );
        let lamp = parts(&picture, 0.0)[0];
        // At some sample places, a lamp that is switched on is almost dark for one to three frames, in
        // the picture and in the glow (#1383). Where this test starts, it is two at most.
        assert!(
            frame < 2 || lamp > 0.1,
            "frame {frame}: {lamp} of the largest lamp glows"
        );
    }
}

// REQ-RND-103, criterion 6
#[test]
fn req_rnd_103_a_lamp_that_moves_leaves_no_light_behind() {
    let mut renderer = require_gpu!(renderer());
    let step = 2.0 * pixel();
    for frame in 1..=48 {
        let world = renderer.world_mut();
        for mut at in world
            .query_filtered::<&mut Transform, With<Material>>()
            .iter_mut(world)
        {
            at.position.x += step;
        }
        let picture = renderer.render_hdr(1).expect("frame should render");
        if frame < 32 {
            continue;
        }
        for (lamp, width) in LAMPS.into_iter().enumerate() {
            let column = WIDTH as f32 / 2.0 + place(lamp).x / pixel() + 2.0 * frame as f32;
            let column = column as i32;
            let behind = light(&picture, column - 40..column - 4) / width.powi(2);
            assert!(
                behind.abs() < 0.01,
                "frame {frame}: {behind} of a lamp of {width} pixels is behind it"
            );
        }
    }
}

// REQ-RND-103, criterion 10
#[test]
fn req_rnd_103_a_lamp_gets_its_glow_back_after_it_was_dark() {
    let mut renderer = require_gpu!(renderer());
    renderer.run(64).expect("frames should render");
    // Hidden for a single frame, and off for longer than the smoothing remembers.
    for dark in [1, 80] {
        shine(&mut renderer, 0.0);
        renderer.run(dark).expect("frames should render");
        shine(&mut renderer, LIGHT);
        renderer.run(179).expect("frames should render");
        let picture = renderer.render_hdr(1).expect("frame should render");
        for (part, width) in parts(&picture, 0.0).into_iter().zip(LAMPS) {
            assert!(
                part > 0.75,
                "dark for {dark} frames: {part} of a lamp of {width} pixels is back"
            );
        }
    }
}

/// What each of the `TINY` lamps gives to bloom in the next frame.
fn next_tiny(renderer: &mut HeadlessRenderer) -> [f32; 4] {
    let picture = renderer.render_hdr(1).expect("frame should render");
    parts_of(TINY, &picture, 0.0)
}

fn tiny_lamps() -> Option<HeadlessRenderer> {
    renderer_with_lamps(TINY, config(Bloom::None, Smoothing::Temporal))
}

// REQ-RND-103, criteria 11 and 12
#[test]
fn req_rnd_103_a_lamp_under_a_pixel_glows_steadily() {
    let mut renderer = require_gpu!(tiny_lamps());
    renderer.run(192).expect("frames should render");
    let mut before = next_tiny(&mut renderer);
    let mut sums = [0.0; 4];
    for frame in 0..64 {
        let now = next_tiny(&mut renderer);
        for (lamp, width) in TINY.into_iter().enumerate() {
            sums[lamp] += now[lamp] / 64.0;
            let step = (now[lamp] - before[lamp]).abs();
            assert!(
                step < 0.1,
                "frame {frame}: a lamp of {width} pixels changes by {step} of its light"
            );
        }
        before = now;
    }
    for (mean, width) in sums.into_iter().zip(TINY) {
        assert!(
            (0.75..1.25).contains(&mean),
            "a lamp of {width} pixels gives {mean} of its light"
        );
    }
}

// REQ-RND-103, criterion 13
#[test]
fn req_rnd_103_a_lamp_under_a_pixel_that_goes_out_fades() {
    let mut renderer = require_gpu!(tiny_lamps());
    renderer.run(192).expect("frames should render");
    shine(&mut renderer, 0.0);
    renderer.run(39).expect("frames should render");
    let left = next_tiny(&mut renderer);
    for (left, width) in left.into_iter().zip(TINY) {
        assert!(
            left < 0.01,
            "{left} of a lamp of {width} pixels is left after 40 frames"
        );
    }
}

/// The light that a pixel of the picture gives to bloom, with its colour.
fn for_bloom(pixel: &image::Rgba<f32>) -> Vec3 {
    let [red, green, blue, more] = pixel.0;
    let shown = red.max(green).max(blue);
    Vec3::new(red, green, blue) * ((shown + more) / shown.max(1e-6))
}

// REQ-RND-103, criterion 14
#[test]
fn req_rnd_103_the_glow_of_a_lamp_that_a_frame_misses_keeps_its_colour() {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let behind = Vec3::new(0.0, 0.0, -1.0);
    let wall = 0.01;
    scene.cube(behind, Vec3::new(60.0, 40.0, 0.1), glowing(Vec3::Z, wall));
    for (lamp, width) in TINY.iter().enumerate() {
        let size = Vec3::new(width * pixel(), width * pixel(), 0.001);
        scene.cube(place(lamp), size, glowing(Vec3::X, LIGHT));
    }
    let config = config(Bloom::None, Smoothing::Temporal);
    let new = || HeadlessRenderer::new(scene.doc.clone(), config.clone(), WIDTH, HEIGHT);
    let mut renderer = require_gpu!(gpu_driver::open(new));
    renderer.run(192).expect("frames should render");
    for frame in 0..SAMPLE_PLACES {
        let picture = renderer.render_hdr(1).expect("frame should render");
        for (lamp, width) in TINY.into_iter().enumerate() {
            let column = (WIDTH as f32 / 2.0 + place(lamp).x / pixel()) as u32;
            let row = (HEIGHT as f32 / 2.0 - place(lamp).y / pixel()) as u32;
            let around =
                (row - 4..row + 5).flat_map(|y| (column - 4..column + 5).map(move |x| (x, y)));
            let light: Vec3 = around
                .map(|(x, y)| for_bloom(picture.get_pixel(x, y)))
                .sum();
            // The wall gives its own light to each of the 81 pixels.
            assert!(
                light.z - 81.0 * wall < 0.1 * light.x,
                "frame {frame}: the red glow of a lamp of {width} pixels is {light}"
            );
        }
    }
}

/// How much of its light each lamp gives to bloom, while the camera goes aside by `step` pixels of
/// the lamps in a frame, before a wall that is `behind` metres behind them.
fn going_aside(step: f32, behind: f32) -> Option<Vec<[f32; 4]>> {
    let mut scene = scene(LAMPS);
    let wall = Vec3::new(400.0, 200.0, 0.1);
    scene.cube(Vec3::NEG_Z * behind, wall, matte(0.0, 0.0, 0.0));
    let config = config(Bloom::None, Smoothing::Temporal);
    let new = || HeadlessRenderer::new(scene.doc.clone(), config.clone(), WIDTH, HEIGHT);
    let mut renderer = gpu_driver::open(new)?;
    renderer.run(64).expect("frames should render");
    let mut all = Vec::new();
    for frame in 1..=48 {
        let gone = step * frame as f32;
        let eye = Vec3::new(gone * pixel(), 0.0, DISTANCE);
        renderer.move_camera(eye, Quat::IDENTITY);
        let picture = renderer.render_hdr(1).expect("frame should render");
        let part = |lamp: usize| {
            let column = WIDTH as f32 / 2.0 + place(lamp).x / pixel() - gone;
            light(&picture, column as i32 - 40..column as i32 + 41) / LAMPS[lamp].powi(2)
        };
        all.push(std::array::from_fn(part));
    }
    Some(all.split_off(24))
}

/// The most that the light of a lamp changes from one frame to the next, as a part of it.
fn largest_change(frames: &[[f32; 4]], lamp: usize) -> f32 {
    let changes = frames.windows(2).map(|two| two[1][lamp] - two[0][lamp]);
    changes.map(f32::abs).fold(0.0, f32::max)
}

// REQ-RND-112, criterion 2
#[test]
fn req_rnd_112_the_glow_of_a_lamp_is_steady_while_the_camera_turns() {
    for still in [64, 65, 66, 67] {
        let frames = require_gpu!(turning(still));
        for (lamp, width) in LAMPS.into_iter().enumerate().take(2) {
            let change = largest_change(&frames, lamp);
            println!("{width} pixels, start {still}: {change:.3}");
            assert!(
                change <= 0.09,
                "a lamp of {width} pixels changes by {change} of its light at once"
            );
        }
    }
}

// REQ-RND-112, criterion 3
#[test]
fn req_rnd_112_a_lamp_leaves_no_light_on_the_wall_behind_it() {
    for (step, behind) in [(0.3, 20.0), (1.5, 20.0), (3.0, 20.0), (1.5, 1.0)] {
        let frames = require_gpu!(going_aside(step, behind));
        for (lamp, width) in LAMPS.into_iter().enumerate() {
            let mean = frames.iter().map(|parts| parts[lamp]).sum::<f32>() / frames.len() as f32;
            println!("{width} pixels, {step} aside, {behind} m before a wall: {mean:.2}");
            assert!(
                mean <= 1.2,
                "a lamp of {width} pixels gives {mean} of its light"
            );
        }
    }
}
