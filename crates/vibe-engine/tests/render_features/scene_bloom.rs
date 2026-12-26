//! The strength and the width of bloom, as a scene sets them (REQ-RND-097, ADR-0177).
//!
//! The tests measure light, which a picture of 8 bits cannot hold: each scene is drawn at
//! several exposures, and every pixel is read from the brightest one that shows it.

use crate::common::*;
use crate::gpu_driver;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    Bloom, BloomSettings, DirectionalLight, RenderConfig, SceneBloom, Smoothing, Tonemapping,
};
use vibe_engine::scene::SceneBuilderExt;

/// The exposures of the pictures, in stops, the brightest first.
const STOPS: [f32; 5] = [8.0, 3.0, -2.0, -7.5, -13.0];
/// How far the camera is from the lamp, in metres.
const DISTANCE: f32 = 5.0;

/// The light of a square picture.
struct Light {
    side: usize,
    pixels: Vec<f32>,
}

impl Light {
    fn sum(&self) -> f32 {
        self.pixels.iter().sum()
    }

    /// How far from the middle of the picture nine tenths of its light are, in percent of
    /// its height.
    fn width(&self) -> f32 {
        let middle = self.side as f32 / 2.0;
        let away = |i: usize| {
            let (x, y) = ((i % self.side) as f32 + 0.5, (i / self.side) as f32 + 0.5);
            (x - middle).hypot(y - middle)
        };
        let mut by_distance: Vec<_> = self.pixels.iter().enumerate().collect();
        by_distance.sort_by(|a, b| away(a.0).total_cmp(&away(b.0)));
        let (all, mut so_far) = (self.sum(), 0.0);
        let last = by_distance.into_iter().find(|(_, light)| {
            so_far += **light;
            so_far >= 0.9 * all
        });
        away(last.expect("there is light").0) / self.side as f32 * 100.0
    }
}

/// The size in metres, at the lamp, of a pixel of a picture with `side` pixels.
fn pixel_size(side: u32) -> f32 {
    2.0 * DISTANCE * 30f32.to_radians().tan() / side as f32
}

/// A square lamp of `size` metres with `light`, `aside` metres from the middle, in the dark.
fn lamp(size: f32, light: f32, aside: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let place = Vec3::new(aside, aside, -size / 2.0);
    scene.cube(place, Vec3::splat(size), glowing(Vec3::ONE, light));
    scene
}

fn config(bloom: Option<BloomSettings>, smoothing: Smoothing) -> RenderConfig {
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    config.tonemapping = Tonemapping::None;
    config.bloom = bloom.map_or(Bloom::None, Bloom::Glow);
    config.smoothing = smoothing;
    config
}

/// Bloom that puts the glow alone into the picture, of `width` percent.
fn only_glow(width: f32) -> BloomSettings {
    BloomSettings {
        strength: 100.0,
        width,
        ..BloomSettings::default()
    }
}

/// The light that a value of a picture stands for.
fn linear(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The light of the first frame of `scene` in a square of `side` pixels.
fn light(scene: &TestScene, config: &RenderConfig, side: u32) -> Option<Light> {
    let mut pixels: Vec<Option<f32>> = vec![None; (side * side) as usize];
    for stops in STOPS {
        let mut config = config.clone();
        config.output.exposure = stops;
        let new = || HeadlessRenderer::new(scene.doc.clone(), config.clone(), side, side);
        let mut renderer = gpu_driver::open(new)?;
        let image = renderer.render(1).expect("frame should render");
        for (pixel, shown) in pixels.iter_mut().zip(image.pixels()) {
            let value = shown.0[1];
            if pixel.is_none() && value < 250 {
                *pixel = Some(linear(value) / stops.exp2());
            }
        }
    }
    let pixels = pixels
        .into_iter()
        .map(|p| p.expect("dark enough"))
        .collect();
    let side = side as usize;
    Some(Light { side, pixels })
}

// REQ-RND-097, criterion 1
#[test]
fn req_rnd_097_the_glow_is_as_wide_at_1080_as_at_1440_lines() {
    for width in [2.25, 4.5, 9.0] {
        // Half a percent of the height of the picture.
        let scene = lamp(pixel_size(200), 20.0, 0.0);
        let config = config(Some(only_glow(width)), Smoothing::None);
        let small = require_gpu!(light(&scene, &config, 1080)).width();
        let large = light(&scene, &config, 1440).expect("a GPU").width();
        for (found, lines) in [(small, 1080), (large, 1440)] {
            assert!(
                (found / width - 1.0).abs() < 0.05,
                "a glow of {width} % is {found} % wide at {lines} lines"
            );
        }
        assert!((large / small - 1.0).abs() < 0.05, "{small} and {large}");
    }
}

// REQ-RND-097, criteria 2 and 3. A picture that has settled or moves is in `small_lamps.rs`.
#[test]
fn req_rnd_097_a_bulb_of_two_pixels_gives_all_its_light_to_the_glow_wherever_it_is() {
    let pixel = pixel_size(1080);
    // The light that is really there: smoothing takes light from small lamps in the picture, and
    // the glow has it all the same.
    let there = config(None, Smoothing::None);
    for smoothing in [Smoothing::Temporal, Smoothing::None] {
        for aside in [0.0, 0.25, 0.5, 0.75] {
            let scene = lamp(2.0 * pixel, 100.0, aside * pixel);
            let bare = require_gpu!(light(&scene, &there, 1080)).sum();
            let glow = config(Some(only_glow(4.5)), smoothing);
            let glow = light(&scene, &glow, 1080).expect("a GPU").sum();
            assert!(bare > 5.0, "the bulb is in the picture: {bare}");
            assert!(
                (glow / bare - 1.0).abs() < 0.01,
                "{glow} of {bare} at {aside} with {smoothing:?}"
            );
        }
    }
}

// REQ-RND-103: the picture carries the light for bloom in its alpha, also through the step from
// the size that is drawn to that of the display.
#[test]
fn req_rnd_103_the_light_for_bloom_goes_through_a_change_of_the_size() {
    let scene = lamp(4.0 * pixel_size(1080), 100.0, 0.0);
    for scale in [0.5, 1.5] {
        let [with, without] = [Smoothing::Temporal, Smoothing::None].map(|smoothing| {
            let mut config = config(Some(only_glow(4.5)), smoothing);
            config.output.scale = scale;
            light(&scene, &config, 1080).map(|light| light.sum())
        });
        let (with, without) = (require_gpu!(with), require_gpu!(without));
        assert!(
            (with / without - 1.0).abs() < 0.05,
            "at a scale of {scale}, the glow has {with} of {without}"
        );
    }
}

// REQ-RND-097, criterion 4
#[test]
fn req_rnd_097_without_smoothing_a_glint_is_limited() {
    // Eight pixels, and not a lamp of one or two.
    let scene = lamp(8.0 * pixel_size(1080), 4000.0, 0.0);
    // Not read from a picture: all pixels of the lamp have the same value there, so a single step
    // of its 8 bits changes the sum by more than one percent.
    let there = 8.0 * 8.0 * 4000.0;
    let kept = |smoothing| {
        let glow = config(Some(only_glow(4.5)), smoothing);
        Some(light(&scene, &glow, 1080)?.sum() / there)
    };
    let rough = require_gpu!(kept(Smoothing::None));
    assert!(rough < 0.1, "{rough} of the glint glows");
    let smooth = kept(Smoothing::Temporal).expect("a GPU");
    assert!((smooth - 1.0).abs() < 0.01, "{smooth} of it with smoothing");
}

/// `scene` with an entity that carries `bloom`.
fn with_bloom(mut scene: TestScene, bloom: SceneBloom) -> TestScene {
    let place = scene.doc.spawn("Environment");
    place.component("SceneBloom", &bloom).build();
    scene
}

// REQ-RND-097, criterion 5
#[test]
fn req_rnd_097_at_no_strength_there_is_no_pass() {
    let scene = lamp(0.4, 20.0, 0.0);
    let counts = |scene: &TestScene, bloom| {
        let mut renderer = scene.renderer(&config(bloom, Smoothing::None))?;
        renderer.run(3).expect("frame should render");
        Some(renderer.frame_counts())
    };
    let without = require_gpu!(counts(&scene, None));
    let on = Some(BloomSettings::default());
    assert_ne!(counts(&scene, on), Some(without), "bloom has passes");
    let none = BloomSettings {
        strength: 0.0,
        ..BloomSettings::default()
    };
    assert_eq!(counts(&scene, Some(none)), Some(without), "of the game");
    let none = SceneBloom {
        strength: 0.0,
        ..SceneBloom::default()
    };
    let scene = with_bloom(scene, none);
    assert_eq!(counts(&scene, on), Some(without), "of the scene");
}

// REQ-RND-097, criterion 6
#[test]
fn req_rnd_097_the_scene_sets_the_bloom_that_the_project_has_on() {
    let bloom = SceneBloom {
        strength: 60.0,
        width: 12.0,
        ..SceneBloom::default()
    };
    let plain = lamp(0.4, 20.0, 0.0);
    let scene = with_bloom(lamp(0.4, 20.0, 0.0), bloom);
    let project = config(Some(BloomSettings::default()), Smoothing::None);
    let asked = BloomSettings::default().in_scene(Some(bloom));
    let game = config(Some(asked), Smoothing::None);

    let by_scene = require_gpu!(scene.shoot("bloom_by_scene", &project, 2));
    let shoot = |scene: &TestScene, name, config| scene.shoot(name, config, 2).expect("a GPU");
    let by_game = shoot(&plain, "bloom_by_game", &game);
    assert_eq!(by_scene.changed_pixels(&by_game), 0);
    let default = shoot(&plain, "bloom_default", &project);
    assert!(by_scene.changed_pixels(&default) > 1000);

    // Without bloom in the project, the scene has none.
    let off = config(None, Smoothing::None);
    let (with, without) = (
        shoot(&scene, "bloom_scene_off", &off),
        shoot(&plain, "bloom_off", &off),
    );
    assert_eq!(with.changed_pixels(&without), 0);
}

// REQ-RND-097, criterion 6
#[test]
fn req_rnd_097_a_change_while_the_game_runs_is_in_the_next_frame() {
    let project = config(Some(BloomSettings::default()), Smoothing::None);
    let wide = SceneBloom {
        strength: 60.0,
        width: 12.0,
        ..SceneBloom::default()
    };
    let scene = lamp(0.4, 20.0, 0.0);
    let mut renderer = require_gpu!(scene.renderer(&project));
    let before = scene.shoot_with(&mut renderer, "bloom_live_before", 2);
    renderer.world_mut().insert_resource(wide);
    let after = scene.shoot_with(&mut renderer, "bloom_live_after", 1);
    assert_eq!(renderer.frame_counts().pipelines, 0, "no new pipeline");
    let fresh = with_bloom(lamp(0.4, 20.0, 0.0), wide);
    let fresh = fresh.shoot("bloom_live_fresh", &project, 1).expect("a GPU");
    assert_eq!(after.changed_pixels(&fresh), 0);
    renderer.world_mut().remove_resource::<SceneBloom>();
    let back = scene.shoot_with(&mut renderer, "bloom_live_back", 1);
    assert_eq!(back.changed_pixels(&before), 0);
}
