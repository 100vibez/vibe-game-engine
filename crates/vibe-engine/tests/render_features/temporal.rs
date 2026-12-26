//! Temporal anti-aliasing: still pictures, and objects and cameras that move.

use crate::common::*;
use crate::post_processing::{blended_pixels, edge_scene};
use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    sample_place, Bloom, BloomSettings, Dithering, RenderConfig, Smoothing, SAMPLE_PLACES,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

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

/// As [`config`] and without dithering, for a test that compares a picture with the mean of many
/// samples to less than a step of 8 bits, which is what dithering adds (REQ-RND-108).
fn to_the_step(taa: bool) -> RenderConfig {
    let mut config = config(taa);
    config.output.dithering = Dithering::Off;
    config
}

/// The picture with 16 samples for each pixel, each rounded to the nearest step.
fn many_samples(scene: &TestScene) -> Option<image::RgbaImage> {
    const TIMES: u32 = 4;
    let size = (WIDTH * TIMES, HEIGHT * TIMES);
    crate::gpu_driver::keep_driver_loaded();
    let config = scene.with_light(&to_the_step(false));
    let renderer = HeadlessRenderer::new(scene.doc.clone(), config, size.0, size.1);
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
    // The differences are under a step of 8 bits, and dithering moves a pixel by up to a step.
    let without = require_gpu!(scene.shoot("taa_samples_off", &to_the_step(false), 1));
    let with = require_gpu!(scene.shoot("taa_samples_on", &to_the_step(true), 64));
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

/// The bar, with a light that is much brighter than white.
fn bright_bar(renderer: &mut HeadlessRenderer) {
    let world = renderer.world_mut();
    for mut material in world.query::<&mut Material>().iter_mut(world) {
        if material.emissive_intensity > 0.0 {
            material.emissive_intensity = BRIGHT;
        }
    }
}

/// Light of the bright bar. Tone mapping makes everything above 1 white.
const BRIGHT: f32 = 20.0;

// REQ-RND-021, criterion 5
#[test]
fn req_rnd_021_taa_mixes_light_before_bloom_and_tone_mapping() {
    let scene = edge_scene(0.0);
    // Pixels at the edge whose light is brighter than white and darker than the bar.
    let between = |taa: bool| {
        let mut renderer = scene.renderer(&config(taa))?;
        bright_bar(&mut renderer);
        let light = renderer.render_hdr(32).expect("frames should render");
        let values: Vec<f32> = light.pixels().map(|pixel| pixel.0[1]).collect();
        let brightest = values.iter().copied().fold(0.0, f32::max);
        assert!((brightest - BRIGHT).abs() < 0.1, "the bar has {brightest}");
        let mixed = |value: &&f32| (1.5..0.9 * BRIGHT).contains(*value);
        Some(values.iter().filter(mixed).count())
    };
    let without = require_gpu!(between(false));
    let with = between(true).expect("there is a GPU");
    assert_eq!(without, 0, "the light of the scene has no such values");
    // The edges of the bar give 224 of them on an RTX 2080 Super. Any one shows the order.
    assert!(with > 0, "no pixel holds mixed light");

    // The passes are listed in the order in which they ran.
    let mut config = config(true);
    config.bloom = Bloom::Glow(BloomSettings::default());
    let mut renderer = scene.renderer(&config).expect("there is a GPU");
    renderer.set_measuring(true);
    // Each call waits for the GPU, so the times of the first frame come with the second, or with
    // the third where the passes take their own time.
    for _ in 0..3 {
        renderer.run(1).expect("a frame should render");
    }
    let times = renderer.frame_times().expect("the first frame is done");
    let names: Vec<&str> = times.passes.iter().map(|pass| pass.name.as_str()).collect();
    let place = |name: &str| {
        let place = names.iter().position(|pass| *pass == name);
        place.unwrap_or_else(|| panic!("no pass {name} in {names:?}"))
    };
    assert!(place("opaque") < place("taa"), "{names:?}");
    assert!(place("taa") < place("bloom"), "{names:?}");
    assert!(place("bloom") < place("tonemap"), "{names:?}");
}

// REQ-RND-021, criterion 6
#[test]
fn req_rnd_021_no_old_picture_is_mixed_in_after_a_pause() {
    // After so many frames, the next frame of this renderer has the same sample place as the first
    // frame of another.
    let same = |frame: &u32| sample_place(*frame) == sample_place(0);
    let round = (SAMPLE_PLACES..1000).find(same).expect("places repeat");
    let (before, after) = (edge_scene(-1.0), edge_scene(1.0));
    let picture = |pause: bool| {
        let mut renderer = before.renderer(&config(true))?;
        renderer.run(round).expect("frames should render");
        if pause {
            renderer.set_config(before.with_light(&config(false)));
        }
        move_bar(&mut renderer, 2.0);
        if pause {
            renderer.run(3).expect("frames should render");
            renderer.set_config(before.with_light(&config(true)));
        }
        Some(renderer.render_hdr(1).expect("a frame should render"))
    };
    let mut fresh = require_gpu!(after.renderer(&config(true)));
    let fresh = fresh.render_hdr(1).expect("a frame should render");
    let with_pause = picture(true).expect("there is a GPU");
    let without = picture(false).expect("there is a GPU");
    assert!(
        with_pause.as_raw() == fresh.as_raw(),
        "the first frame after a pause is not like the first frame of all"
    );
    assert!(
        without.as_raw() != fresh.as_raw(),
        "a history makes no difference, so the test shows nothing"
    );
}

/// The bar of the scene, seen from the same side without perspective and from `distance`.
fn flat_edge_scene(place: f32, distance: f32) -> TestScene {
    let mut scene = edge_scene(place);
    scene.eye = scene.eye.normalize() * distance;
    let mut other = SceneDocument::new("camera");
    let camera = other.spawn("Camera").position_vec(scene.eye);
    let camera = camera.looking_at(scene.target).camera_orthographic(7.0);
    camera.build();
    scene.doc.entities[0] = other.entities.remove(0);
    scene
}

// REQ-RND-021, criterion 7
#[test]
fn req_rnd_021_a_still_picture_without_perspective_is_smooth_at_every_distance() {
    for distance in [7.0, 300.0] {
        let scene = flat_edge_scene(0.0, distance);
        let name = |what: &str| format!("taa_flat_{distance}_{what}");
        // The differences are under a step of 8 bits, and dithering moves a pixel by up to a step.
        let without = require_gpu!(scene.shoot(&name("off"), &to_the_step(false), 1));
        let mut renderer = require_gpu!(scene.renderer(&to_the_step(true)));
        let with = scene.shoot_with(&mut renderer, &name("on"), 64);
        let next = scene.shoot_with(&mut renderer, &name("next"), 1);
        let exact = many_samples(&scene).expect("there is a GPU");

        let before = difference(&without.image, &exact);
        let after = difference(&with.image, &exact);
        assert!(before > 0.1, "{distance}: the scene has no edges: {before}");
        assert!(
            after < before * 0.5,
            "{distance}: {before} without, {after} with"
        );
        let flicker = with.difference(&next);
        assert!(flicker < 0.001, "{distance}: it still changes: {flicker}");
    }
}

// REQ-RND-021, criterion 7
#[test]
fn req_rnd_021_an_object_that_moves_without_perspective_leaves_no_trail() {
    const STEP: f32 = 0.04;
    let (start, end) = (
        flat_edge_scene(0.0, 300.0),
        flat_edge_scene(20.0 * STEP, 300.0),
    );
    check_in_motion("taa_flat_moving", &start, &end, |renderer, _| {
        move_bar(renderer, STEP);
    });
}

/// Light of the thin line. Everything around it is black.
const LINE_LIGHT: f32 = 100.0;

/// What a picture shows of the line, on average in the rows in the middle.
#[derive(Debug, Default)]
struct Line {
    /// The light, squeezed as TAA mixes it: about how many pixels look full.
    light: f32,
    /// How many pixels are white on the screen. At rest, the half covered pixels at the edges lie
    /// at the limit, so this is compared with the width of the line.
    width: f32,
    /// The brightest pixel of all.
    brightest: f32,
}

fn line(picture: &image::Rgba32FImage) -> Line {
    let rows = HEIGHT / 4..HEIGHT * 3 / 4;
    let part = 1.0 / rows.len() as f32;
    let mut line = Line::default();
    for (x, y) in rows.flat_map(|y| (0..WIDTH).map(move |x| (x, y))) {
        let light = picture.get_pixel(x, y).0[1];
        line.light += part * light / (1.0 + light);
        line.width += if light > 1.0 { part } else { 0.0 };
        line.brightest = line.brightest.max(light);
    }
    line
}

// REQ-RND-021, criterion 8
#[test]
fn req_rnd_021_a_thin_bright_line_keeps_its_width_in_motion() {
    // The places of the samples repeat.
    const ROUND: u32 = SAMPLE_PLACES;
    let mut scene = TestScene::new(Vec3::Z * 10.0, Vec3::ZERO);
    let (x, _) = scene.pixel(Vec3::X, WIDTH, HEIGHT);
    let pixel = 1.0 / (x as f32 - WIDTH as f32 / 2.0);
    let size = Vec3::new(3.0 * pixel, 20.0, 0.01);
    scene.cube(Vec3::ZERO, size, glowing(Vec3::ONE, LINE_LIGHT));
    let mut renderer = require_gpu!(scene.renderer(&config(true)));
    let still = line(&renderer.render_hdr(64).expect("frames should render"));
    // Pixels in each frame. The line is a little more than three pixels wide, as `pixel` comes
    // from whole pixels, so its edges are never exactly at the place of a sample.
    for step in [0.1, 0.3, 0.5, 0.7, 1.3, 2.4] {
        let (mut light, mut width, mut brightest) = (0.0, 0.0, 0.0_f32);
        for frame in 0..3 * ROUND {
            let eye = scene.eye + Vec3::X * pixel * step * frame as f32;
            renderer.move_camera(eye, Quat::IDENTITY);
            let moving = line(&renderer.render_hdr(1).expect("a frame should render"));
            brightest = brightest.max(moving.brightest);
            if frame >= 2 * ROUND {
                light += moving.light / ROUND as f32;
                width += moving.width / ROUND as f32;
            }
        }
        let more = light / still.light - 1.0;
        assert!(more.abs() < 0.08, "{step}: {more} more light than at rest");
        assert!((width - 3.0).abs() < 0.5, "{step}: {width} pixels wide");
        let limit = 1.02 * LINE_LIGHT;
        assert!(brightest < limit, "{step}: a pixel has {brightest}");
    }
}
