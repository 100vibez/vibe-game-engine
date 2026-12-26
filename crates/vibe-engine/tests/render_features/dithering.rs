//! The noise before the picture is rounded to the steps of its target, through the whole
//! renderer (REQ-RND-108, ADR-0188). What the tone mapping pass writes is measured in
//! `crates/vibe-renderer/src/rounding/tests/`.

use image::RgbaImage;
use vibe_engine::renderer::{
    DebugVisualization, Dithering, FxaaSettings, RenderConfig, SceneDithering, SceneFilm, Smoothing,
};

use crate::common::*;
use crate::scene_film::{plain, wall};

mod between_frames;

/// The grey of the wall in steps of 8 bits: between two steps.
const GREY: f32 = 20.3;

/// A project with `noise`, whose picture is the light itself.
fn project(noise: Dithering) -> RenderConfig {
    let mut config = plain();
    config.output.dithering = noise;
    config
}

/// A film that chooses `noise` and nothing else.
fn scene(noise: SceneDithering) -> SceneFilm {
    SceneFilm {
        dithering: noise,
        ..SceneFilm::default()
    }
}

/// The next `count` pictures of the wall with `config` and the film of the scene, or nothing
/// without a GPU.
fn pictures(
    config: &RenderConfig,
    film: Option<SceneFilm>,
    count: usize,
) -> Option<Vec<RgbaImage>> {
    let mut renderer = wall(GREY).renderer(config)?;
    if let Some(film) = film {
        renderer.world_mut().insert_resource(film);
    }
    renderer.run(2).expect("frame should render");
    let picture = |_| renderer.render(1).expect("frame should render");
    Some((0..count).map(picture).collect())
}

/// How many pixels have each green value.
fn greens(picture: &RgbaImage) -> [usize; 256] {
    let mut counts = [0; 256];
    for pixel in picture.pixels() {
        counts[usize::from(pixel[1])] += 1;
    }
    counts
}

fn mean(counts: &[usize; 256]) -> f32 {
    let sum: usize = counts
        .iter()
        .enumerate()
        .map(|(value, count)| value * count)
        .sum();
    sum as f32 / counts.iter().sum::<usize>() as f32
}

/// Whether the wall has the noise: the two steps around its grey are both there, the mean is
/// the grey, and no pixel is further than the noise reaches.
fn has_noise(picture: &RgbaImage) -> bool {
    let counts = greens(picture);
    let pixels = (picture.width() * picture.height()) as usize;
    let near = counts[19] + counts[20] + counts[21];
    counts[20] > pixels / 2
        && counts[21] > pixels / 8
        && near == pixels
        && (mean(&counts) - GREY).abs() < 0.03
}

/// Whether every pixel of the wall is the nearest step.
fn is_flat(picture: &RgbaImage) -> bool {
    greens(picture)[20] == (picture.width() * picture.height()) as usize
}

// REQ-RND-108, criterion 6
#[test]
fn req_rnd_108_a_frame_has_the_still_pattern_unless_its_project_turns_it_off() {
    let by_default = require_gpu!(pictures(&plain(), None, 1));
    assert!(
        has_noise(&by_default[0]),
        "{:?}",
        &greens(&by_default[0])[18..23]
    );
    let still = pictures(&project(Dithering::Still), None, 1).expect("a GPU");
    assert!(
        by_default[0] == still[0],
        "the default is the still pattern"
    );
    let off = pictures(&project(Dithering::Off), None, 1).expect("a GPU");
    assert!(is_flat(&off[0]), "{:?}", &greens(&off[0])[18..23]);
}

// REQ-RND-108, criterion 6
#[test]
fn req_rnd_108_a_scene_chooses_another_than_its_project() {
    let quiet = project(Dithering::Off);
    let still = scene(SceneDithering::Still);
    let with = require_gpu!(pictures(&quiet, Some(still), 1));
    assert!(has_noise(&with[0]), "the scene turns it on");
    let off = scene(SceneDithering::Off);
    let without = pictures(&plain(), Some(off), 1).expect("a GPU");
    assert!(is_flat(&without[0]), "the scene turns it off");
    // A scene can have a new pattern in every frame in a project with the still one.
    let new = scene(SceneDithering::NewEachFrame);
    let moving = pictures(&plain(), Some(new), 2).expect("a GPU");
    assert!(has_noise(&moving[0]) && moving[0] != moving[1]);
    // A film that leaves it to the project has what the project has.
    let as_project = SceneFilm::default();
    let project_on = pictures(&plain(), Some(as_project), 1).expect("a GPU");
    assert!(project_on[0] == pictures(&plain(), None, 1).expect("a GPU")[0]);
    let project_off = pictures(&quiet, Some(as_project), 1).expect("a GPU");
    assert!(is_flat(&project_off[0]));
}

// REQ-RND-108, criterion 3
#[test]
fn req_rnd_108_a_picture_that_stands_still_is_the_same_in_every_frame_with_the_still_pattern() {
    let still = require_gpu!(pictures(&project(Dithering::Still), None, 3));
    assert!(still[0] == still[1] && still[1] == still[2]);
    let new = pictures(&project(Dithering::NewEachFrame), None, 3).expect("a GPU");
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        assert!(has_noise(&new[a]) && has_noise(&new[b]));
        let changed = new[a].pixels().zip(new[b].pixels()).filter(|(a, b)| a != b);
        let pixels = (new[a].width() * new[a].height()) as usize;
        assert!(changed.count() > pixels / 4, "frames {a} and {b}");
    }
}

// REQ-RND-108, criterion 8
#[test]
fn req_rnd_108_fast_smoothing_after_it_leaves_the_noise_as_it_is() {
    let plain = require_gpu!(pictures(&plain(), None, 1));
    let mut smoothed = plain_with_fast_smoothing();
    let with = pictures(&smoothed, None, 1).expect("a GPU");
    assert!(has_noise(&with[0]), "{:?}", &greens(&with[0])[18..23]);
    // The picture is rounded once, by fast smoothing: a wall without an edge is the wall of
    // tone mapping alone, but for the few pixels that the floats between the two move. On a
    // dark wall that is less than 1 in 100.
    let apart = |(a, b): (&image::Rgba<u8>, &image::Rgba<u8>)| a[1].abs_diff(b[1]);
    let moved: Vec<u8> = plain[0].pixels().zip(with[0].pixels()).map(apart).collect();
    let pixels = moved.iter().filter(|by| **by > 0).count();
    assert!(moved.iter().all(|by| *by <= 1), "by more than a step");
    assert!(pixels * 100 <= moved.len(), "{pixels} pixels");
    smoothed.output.dithering = Dithering::Off;
    let without = pictures(&smoothed, None, 1).expect("a GPU");
    assert!(is_flat(&without[0]));
}

fn plain_with_fast_smoothing() -> RenderConfig {
    let mut config = plain();
    config.smoothing = Smoothing::Fast(FxaaSettings::default());
    config
}

// REQ-RND-108, criterion 6
#[test]
fn req_rnd_108_the_values_of_a_debug_view_have_no_noise() {
    // Also where fast smoothing is the pass that rounds.
    for smoothing in [Smoothing::None, Smoothing::Fast(FxaaSettings::default())] {
        let view = |noise, of_scene| {
            let mut config = project(noise);
            config.smoothing = smoothing;
            config.debug.mode = Some(DebugVisualization::Depth);
            pictures(&config, Some(scene(of_scene)), 1)
        };
        let off = require_gpu!(view(Dithering::Off, SceneDithering::Off));
        let on = [
            (Dithering::Still, SceneDithering::AsProject),
            (Dithering::Off, SceneDithering::NewEachFrame),
        ];
        for (noise, of_scene) in on {
            let shown = view(noise, of_scene).expect("a GPU");
            assert!(off[0] == shown[0], "{noise:?} {of_scene:?} {smoothing:?}");
        }
    }
}
