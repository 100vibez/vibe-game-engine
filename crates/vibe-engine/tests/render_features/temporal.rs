//! Temporal anti-aliasing: still pictures, and objects and cameras that move.

use crate::common::*;
use crate::post_processing::{blended_pixels, edge_scene};
use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{RenderConfig, Smoothing};

fn config(taa: bool) -> RenderConfig {
    RenderConfig {
        smoothing: if taa {
            Smoothing::Temporal
        } else {
            Smoothing::None
        },
        ..Default::default()
    }
}

/// The picture with 16 samples for each pixel.
fn many_samples(scene: &TestScene) -> Option<image::RgbaImage> {
    const TIMES: u32 = 4;
    let size = (WIDTH * TIMES, HEIGHT * TIMES);
    let renderer = HeadlessRenderer::new(scene.doc.clone(), config(false), size.0, size.1);
    let large = renderer.ok()?.render(1).expect("frame should render");
    let linear = |v: u8| (f32::from(v) / 255.0).powf(2.2);
    Some(image::RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
        let mut sum = [0.0; 3];
        for i in 0..TIMES * TIMES {
            let pixel = large.get_pixel(x * TIMES + i % TIMES, y * TIMES + i / TIMES);
            for (sum, value) in sum.iter_mut().zip(pixel.0) {
                *sum += linear(value) / (TIMES * TIMES) as f32;
            }
        }
        let [r, g, b] = sum.map(|v| (v.powf(1.0 / 2.2) * 255.0).round() as u8);
        image::Rgba([r, g, b, 255])
    }))
}

/// Mean difference in green (0..255) in the middle of two pictures, without the sky.
fn difference(a: &image::RgbaImage, b: &image::RgbaImage) -> f32 {
    let (mut sum, mut count) = (0.0, 0.0);
    for y in 0..HEIGHT {
        for x in WIDTH / 4..WIDTH * 3 / 4 {
            sum += f32::from(a.get_pixel(x, y).0[1].abs_diff(b.get_pixel(x, y).0[1]));
            count += 1.0;
        }
    }
    sum / count
}

// REQ-RND-021
#[test]
fn taa_softens_edges_and_settles() {
    let scene = edge_scene(0.0);
    let without = require_gpu!(scene.shoot("taa_off", &config(false), 1));
    let mut renderer = require_gpu!(scene.renderer(&config(true)));
    let first = scene.shoot_with(&mut renderer, "taa_on", 64);
    let second = scene.shoot_with(&mut renderer, "taa_on_next", 1);
    let (before, after) = (blended_pixels(&without), blended_pixels(&first));
    assert!(before < 20, "scene is not black and white: {before}");
    assert!(after > 180, "only {after} blended pixels along the edges");
    let flicker = first.difference(&second);
    assert!(
        flicker < 0.001,
        "image still changes between frames: {flicker}"
    );
}

// REQ-RND-021
#[test]
fn taa_is_close_to_many_samples_for_each_pixel() {
    let scene = edge_scene(0.0);
    let without = require_gpu!(scene.shoot("taa_samples_off", &config(false), 1));
    let with = require_gpu!(scene.shoot("taa_samples_on", &config(true), 64));
    let exact = many_samples(&scene).expect("there is a GPU");
    let before = difference(&without.image, &exact);
    let after = difference(&with.image, &exact);
    assert!(after < before * 0.5, "{before} without, {after} with");
}

/// Moves the bar of the scene to the side.
fn move_bar(renderer: &mut HeadlessRenderer, step: f32) {
    let world = renderer.world_mut();
    let mut query = world.query_filtered::<&mut Transform, With<Mesh>>();
    for mut transform in query.iter_mut(world) {
        if transform.position.z > -1.0 {
            transform.position.x += step;
        }
    }
}

/// Where the bar is on average in the middle rows, and how wide it is, in pixels.
fn bar(shot: &Shot) -> (f32, f32) {
    let (mut sum, mut places) = (0.0, 0.0);
    let rows = 100..170;
    for y in rows.clone() {
        for x in WIDTH / 4..WIDTH * 3 / 4 {
            let value = (f32::from(shot.image.get_pixel(x, y).0[1]) - 15.0).max(0.0) / 217.0;
            let light = value.powf(2.2);
            sum += light;
            places += light * x as f32;
        }
    }
    (places / sum, sum / rows.len() as f32)
}

/// Checks the bar after 20 frames in which `advance` moved something.
fn check_in_motion(
    name: &str,
    start: &TestScene,
    end: &TestScene,
    advance: impl Fn(&mut HeadlessRenderer, u32),
) {
    let measure = |taa: bool| {
        let mut renderer = start.renderer(&config(taa))?;
        renderer.run(16).expect("frames should render");
        for step in 1..20 {
            advance(&mut renderer, step);
            renderer.run(1).expect("a frame should render");
        }
        advance(&mut renderer, 20);
        Some(end.shoot_with(&mut renderer, &format!("{name}_{taa}"), 1))
    };
    let (plain, smooth) = (require_gpu!(measure(false)), require_gpu!(measure(true)));
    let blended = blended_pixels(&smooth);
    assert!(blended > 180, "only {blended} blended pixels");
    // Things move two pixels in each frame. A trail would make the bar wider by as much.
    let ((place, width), (smooth_place, smooth_width)) = (bar(&plain), bar(&smooth));
    let (moved, wider) = (smooth_place - place, smooth_width - width);
    assert!(moved.abs() < 0.25, "the bar is {moved} pixels off");
    assert!(wider.abs() < 1.0, "the bar is {wider} pixels wider");
}

// REQ-RND-021
#[test]
fn taa_smooths_objects_that_move_and_leaves_no_trail() {
    // About two pixels in each frame.
    const STEP: f32 = 0.053;
    let (start, end) = (edge_scene(0.0), edge_scene(20.0 * STEP));
    check_in_motion("taa_moving", &start, &end, |renderer, _| {
        move_bar(renderer, STEP);
    });
}

// REQ-RND-021
#[test]
fn taa_smooths_while_the_camera_moves() {
    let (mut start, end) = (edge_scene(0.0), edge_scene(0.0));
    start.eye.x += 1.0;
    let view = look_at_mat4(end.eye, end.target, Vec3::Y).inverse();
    let rotation = Quat::from_mat4(&view);
    check_in_motion("taa_camera", &start, &end, |renderer, step| {
        let eye = start.eye.lerp(end.eye, step as f32 / 20.0);
        renderer.move_camera(eye, rotation);
    });
}
