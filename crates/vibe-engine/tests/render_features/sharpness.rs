//! Sharpening of the picture, which a project and a scene choose (REQ-RND-135, ADR-0207).

use image::RgbaImage;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    DebugVisualization, DirectionalLight, LocalExposure, RenderConfig, SceneFilm, SceneSharpening,
};

use crate::common::*;
use crate::scene_film::{plain, wall};

/// A project with this sharpness, whose picture is the light itself.
fn project(sharpness: f32) -> RenderConfig {
    let mut config = plain();
    config.output.sharpness = sharpness;
    config
}

/// The film of a scene with a sharpness of its own.
fn own(sharpness: f32) -> SceneFilm {
    SceneFilm {
        sharpening: SceneSharpening::Own,
        sharpness,
        ..SceneFilm::default()
    }
}

/// Upright bars, a few pixels wide, of two warm greys.
fn bars() -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let warm = Vec3::new(1.0, 0.8, 0.6);
    let back = Vec3::new(60.0, 60.0, 0.1);
    scene.cube(Vec3::NEG_Z * 0.1, back, glowing(warm, 0.15));
    for bar in -40..=40 {
        let place = Vec3::new(bar as f32 * 0.1, 0.0, 0.0);
        scene.cube(place, Vec3::new(0.05, 60.0, 0.1), glowing(warm, 0.3));
    }
    scene
}

/// The picture of `scene` with `config`, and with the film of the scene if there is one.
fn picture(scene: &TestScene, config: &RenderConfig, film: Option<SceneFilm>) -> Option<RgbaImage> {
    let mut renderer = scene.renderer(config)?;
    if let Some(film) = film {
        renderer.world_mut().insert_resource(film);
    }
    Some(renderer.render(3).expect("frame should render"))
}

/// How much the green of the pixels spreads around its mean.
fn contrast(picture: &RgbaImage) -> f32 {
    let green = || picture.pixels().map(|pixel| f32::from(pixel[1]));
    let count = (picture.width() * picture.height()) as f32;
    let mean = green().sum::<f32>() / count;
    (green().map(|value| (value - mean).powi(2)).sum::<f32>() / count).sqrt()
}

// REQ-RND-135, criteria 1 and 3
#[test]
fn req_rnd_135_a_project_sharpens_fine_detail_as_much_as_it_asks() {
    let scene = bars();
    let plain = require_gpu!(picture(&scene, &plain(), None));
    let mut before = contrast(&plain);
    for sharpness in [0.0, -1.0, f32::NAN] {
        let same = require_gpu!(picture(&scene, &project(sharpness), None));
        assert!(same == plain, "{sharpness} changes nothing");
    }
    for sharpness in [0.25, 0.5, 1.0] {
        let sharp = require_gpu!(picture(&scene, &project(sharpness), None));
        let now = contrast(&sharp);
        println!("sharpness {sharpness}: contrast {before:.2} to {now:.2}");
        assert!(now > before + 0.5, "{sharpness}: {before} to {now}");
        before = now;
    }
    let most = require_gpu!(picture(&scene, &project(1.0), None));
    let more = require_gpu!(picture(&scene, &project(9.0), None));
    assert!(most == more, "above 1 is 1");
}

// REQ-RND-135, criterion 3
#[test]
fn req_rnd_135_the_hue_of_a_sharpened_edge_stays() {
    let sharp = require_gpu!(picture(&bars(), &project(1.0), None));
    let light = |value: u8| {
        let value = f32::from(value) / 255.0;
        ((value + 0.055) / 1.055).powf(2.4)
    };
    for pixel in sharp.pixels() {
        let [red, green, blue] = [0, 1, 2].map(|channel| light(pixel[channel]));
        assert!(
            (green / red - 0.8).abs() < 0.03 && (blue / red - 0.6).abs() < 0.03,
            "{pixel:?} is not the colour of the bars"
        );
    }
}

// REQ-RND-135, criterion 4
#[test]
fn req_rnd_135_an_even_wall_stays_as_it_is() {
    for grey in [3.0, 40.0, 128.0, 250.0] {
        let plain = require_gpu!(picture(&wall(grey), &project(0.0), None));
        let sharp = require_gpu!(picture(&wall(grey), &project(1.0), None));
        let off = plain.pixels().zip(sharp.pixels());
        let most = off.map(|(a, b)| a[1].abs_diff(b[1])).max();
        assert!(most <= Some(1), "grey {grey}: {most:?} steps of 255");
    }
}

// REQ-RND-135, criterion 5
#[test]
fn req_rnd_135_a_scene_can_have_a_sharpness_of_its_own() {
    let scene = bars();
    let none = require_gpu!(picture(&scene, &project(0.0), None));
    let half = require_gpu!(picture(&scene, &project(0.5), None));
    assert!(none != half);
    let as_project = SceneFilm {
        sharpness: 1.0,
        ..SceneFilm::default()
    };
    for (of_project, film, expected) in [
        (0.0, own(0.5), &half),
        (0.5, own(0.0), &none),
        (1.0, own(0.5), &half),
        (0.5, as_project, &half),
        (0.0, as_project, &none),
    ] {
        let shown = require_gpu!(picture(&scene, &project(of_project), Some(film)));
        assert!(&shown == expected, "{of_project} with {film:?}");
    }
}

// REQ-RND-135, criterion 6
#[test]
fn req_rnd_135_a_debug_view_is_not_sharpened() {
    let scene = bars();
    let view = |sharpness, film| {
        let mut config = project(sharpness);
        config.debug.mode = Some(DebugVisualization::Depth);
        picture(&scene, &config, film)
    };
    let plain = require_gpu!(view(0.0, None));
    assert!(plain == require_gpu!(view(1.0, None)));
    assert!(plain == require_gpu!(view(0.0, Some(own(1.0)))));
}

// REQ-RND-135, criterion 2
#[test]
fn req_rnd_135_the_picture_is_sharpened_with_and_without_local_exposure() {
    let scene = bars();
    for local in [
        LocalExposure::None,
        LocalExposure::BilateralGrid(Default::default()),
    ] {
        let of = |sharpness| {
            let mut config = project(sharpness);
            config.local_exposure = local;
            picture(&scene, &config, None)
        };
        let (plain, sharp) = (require_gpu!(of(0.0)), require_gpu!(of(0.5)));
        let (before, now) = (contrast(&plain), contrast(&sharp));
        assert!(now > 1.05 * before, "{local:?}: {before} to {now}");
    }
}
