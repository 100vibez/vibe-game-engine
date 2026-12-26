//! The glow of a lamp that leaves the picture or comes into it (REQ-RND-106, ADR-0187).

use crate::common::*;
use crate::gpu_driver;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{
    Bloom, BloomSettings, DirectionalLight, Material, RenderConfig, Smoothing, Tonemapping,
};
use vibe_engine::scene::SceneBuilderExt;

/// How far the lamp is from the camera, in metres.
const DISTANCE: f32 = 20.0;
/// How many times brighter than white it is.
const LIGHT: f32 = 100.0;

/// The exposures of the pictures, in stops, the darkest first. A picture of 8 bits cannot hold the
/// middle of a glow and its far parts, so each pixel is read from the brightest that shows it.
const STOPS: [f32; 3] = [-8.0, -3.0, 2.0];

/// The same scene at each of [`STOPS`].
type Views = Vec<HeadlessRenderer>;

/// The way of a lamp across an edge of the picture.
#[derive(Debug, Clone, Copy)]
struct Way {
    /// Lines of the picture, which is 16 to 9.
    lines: u32,
    /// How wide the lamp is, in pixels.
    size: f32,
    /// How far it moves in each frame, in pixels.
    step: f32,
    /// Over the upper edge, and not the right one.
    up: bool,
}

/// A lamp that is large enough to cover all samples of its pixels.
const WAY: Way = Way {
    lines: 540,
    size: 12.0,
    step: 1.0,
    up: false,
};

/// A lamp that goes out within a few frames where nothing beside the picture counts.
const SMALL: Way = Way { size: 4.0, ..WAY };

impl Way {
    /// Pixels between the middle of the picture and a place at an angle of 45 degrees.
    fn focal(self) -> f32 {
        self.lines as f32 / 2.0 / 30f32.to_radians().tan()
    }

    fn half(self) -> f32 {
        let height = self.lines as f32 / 2.0;
        if self.up {
            height
        } else {
            height * 16.0 / 9.0
        }
    }

    /// How the camera is turned to see a lamp straight ahead `outside` pixels past the edge.
    fn turned(self, outside: f32) -> Quat {
        let angle = ((self.half() + outside) / self.focal()).atan();
        if self.up {
            Quat::from_rotation_x(-angle)
        } else {
            Quat::from_rotation_y(angle)
        }
    }

    /// The places of the lamp in each frame, in pixels past the edge.
    fn places(self) -> Vec<f32> {
        let reach = self.lines as f32 * 0.12 + self.size;
        let frames = (2.0 * reach / self.step) as i32;
        (0..=frames).map(|i| i as f32 * self.step - reach).collect()
    }

    /// The lamp straight ahead in the dark. The camera turns, and the lamp stays.
    fn scene(self, lamp: Material) -> TestScene {
        let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
        scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
        let size = self.size / self.focal() * DISTANCE;
        scene.sphere(Vec3::NEG_Z * DISTANCE, size, lamp);
        scene
    }

    fn renderer(self, bloom: BloomSettings) -> Option<Views> {
        self.renderer_of(&self.scene(glowing(Vec3::ONE, LIGHT)), bloom)
    }

    fn renderer_of(self, scene: &TestScene, bloom: BloomSettings) -> Option<Views> {
        let mut config = RenderConfig::default();
        config.debug.uniform_sky = Some(0.0);
        config.tonemapping = Tonemapping::None;
        config.bloom = Bloom::Glow(bloom);
        config.smoothing = Smoothing::Temporal;
        let new = |stops: f32| {
            let mut config = config.clone();
            config.output.exposure = stops;
            let width = self.lines * 16 / 9;
            gpu_driver::open(|| {
                HeadlessRenderer::new(scene.doc.clone(), config.clone(), width, self.lines)
            })
        };
        STOPS.into_iter().map(new).collect()
    }
}

/// Bloom that puts the glow alone into the picture.
fn only_glow() -> BloomSettings {
    BloomSettings {
        strength: 100.0,
        edge: 6.0,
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

/// All light in the next frame.
fn sum(views: &mut [HeadlessRenderer]) -> f32 {
    let pictures = views.iter_mut().map(|view| {
        let picture = view.render(1).expect("frame should render");
        picture.pixels().map(|pixel| pixel.0[1]).collect()
    });
    let pictures: Vec<Vec<u8>> = pictures.collect();
    let light = |pixel: usize| {
        let shown = pictures.iter().zip(STOPS).rev();
        let mut shown = shown.map(|(picture, stops)| (picture[pixel], stops));
        let (value, stops) = shown.find(|(value, _)| *value < 250).expect("dark enough");
        linear(value) / stops.exp2()
    };
    (0..pictures[0].len()).map(light).sum()
}

fn turn(views: &mut [HeadlessRenderer], turned: Quat) {
    for view in views {
        view.move_camera(Vec3::ZERO, turned);
    }
}

/// The light of the glow in each frame, while the lamp is at one of `places` after the other.
fn glow(way: Way, views: &mut [HeadlessRenderer], places: &[f32]) -> Vec<f32> {
    turn(views, way.turned(places[0]));
    for view in views.iter_mut() {
        view.run(40).expect("frames should render");
    }
    let light = places.iter().map(|outside| {
        turn(views, way.turned(*outside));
        sum(views)
    });
    light.collect()
}

/// The largest change from one frame to the next, as a part of the most light.
fn largest_step(light: &[f32]) -> f32 {
    let most = light.iter().copied().fold(0.0, f32::max);
    let steps = light.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    steps.fold(0.0, f32::max) / most
}

/// The light of the glow on the way out and on the way in, each with the places of the lamp.
fn both_ways(way: Way) -> Option<[(&'static str, Vec<f32>, Vec<f32>); 2]> {
    let mut renderer = way.renderer(only_glow())?;
    let places = way.places();
    let out = glow(way, &mut renderer, &places);
    let back: Vec<f32> = places.iter().rev().copied().collect();
    let into = glow(way, &mut renderer, &back);
    Some([("out", places, out), ("in", back, into)])
}

/// The light while the lamp is nearest to a place, `outside` pixels past the edge.
fn at(places: &[f32], light: &[f32], outside: f32) -> f32 {
    let away = |i: &usize| (places[*i] - outside).abs();
    let nearest = (0..places.len()).min_by(|a, b| away(a).total_cmp(&away(b)));
    light[nearest.expect("the way has places")]
}

/// The most of the glow that may come or go in one frame of these tests. Half of a glow is outside
/// when its lamp is at the edge, so even a perfect one changes by a few percent for each pixel.
const MOST_AT_ONCE: f32 = 0.08;

/// No frame changes more than [`MOST_AT_ONCE`] of the glow, a lamp that has just left still glows into
/// the picture, and one that is far outside does not.
fn goes_evenly(way: Way) {
    for (name, places, light) in require_gpu!(both_ways(way)) {
        let step = largest_step(&light);
        // At the side of the picture, a ball is seen wider than in the middle.
        let past = way.size + 1.0;
        let [inside, just_out] = [-past, past].map(|place| at(&places, &light, place));
        let far = at(&places, &light, 1e6);
        assert!(
            step <= MOST_AT_ONCE,
            "{way:?}, {name}: {step} of the glow at once"
        );
        assert!(
            just_out >= 0.3 * inside,
            "{way:?}, {name}: {just_out} of {inside} is left just outside"
        );
        assert!(far <= 0.01 * inside, "{way:?}, {name}: {far} of {inside}");
    }
}

// REQ-RND-106, criteria 1 and 2
#[test]
fn req_rnd_106_the_glow_goes_with_the_lamp_and_comes_with_it() {
    goes_evenly(SMALL);
}

// REQ-RND-106, criteria 1 and 2
#[test]
fn req_rnd_106_the_same_at_the_upper_edge() {
    goes_evenly(Way { up: true, ..SMALL });
}

// REQ-RND-106, criteria 1 and 2: the width is a part of the height, so twice the lines are twice
// the pixels.
#[test]
fn req_rnd_106_the_same_at_twice_the_lines() {
    let twice = Way {
        lines: 1080,
        size: 8.0,
        step: 2.0,
        ..WAY
    };
    goes_evenly(twice);
}

// REQ-RND-106, criterion 3: a lamp of a few pixels goes out in one frame without the repair, and
// has only a few samples in a small picture. Three degrees in a second.
#[test]
fn req_rnd_106_a_small_far_lamp_goes_and_comes_evenly() {
    let small = Way {
        size: 3.0,
        step: 0.8,
        ..WAY
    };
    goes_evenly(small);
}

/// The glow in the picture when the lamp of `scene` is `outside` pixels past the edge.
fn glow_of(scene: &TestScene, outside: f32) -> Option<f32> {
    let mut renderer = WAY.renderer_of(scene, only_glow())?;
    Some(glow(WAY, &mut renderer, &[outside])[0])
}

/// A lamp just outside the picture, as a part of the glow of a plain one there.
fn just_outside(change: impl FnOnce(&mut TestScene), lamp: Material) -> Option<f32> {
    let outside = WAY.size;
    let plain = glow_of(&WAY.scene(glowing(Vec3::ONE, LIGHT)), outside)?;
    assert!(plain > 10.0, "a plain lamp glows into the picture: {plain}");
    let mut scene = WAY.scene(lamp);
    change(&mut scene);
    Some(glow_of(&scene, outside)? / plain)
}

/// Puts a wall between the camera and the lamp.
fn wall(scene: &mut TestScene, material: Material) {
    let size = 6.0 * WAY.size / WAY.focal() * DISTANCE;
    scene.cube(Vec3::NEG_Z * DISTANCE / 2.0, Vec3::splat(size), material);
}

/// A picture of one colour for a material.
fn plain_picture(name: &str, colour: [u8; 4]) -> String {
    split_texture(name, colour, colour)
}

// REQ-RND-106, criterion 4
#[test]
fn req_rnd_106_a_lamp_behind_a_wall_does_not_glow_into_the_picture() {
    let lamp = || glowing(Vec3::ONE, LIGHT);
    let dark = matte(0.0, 0.0, 0.0);
    let hidden = require_gpu!(just_outside(|scene| wall(scene, dark), lamp()));
    assert!(hidden < 0.01, "{hidden} of the glow comes through the wall");

    let holes = plain_picture("edge_holes", [0, 0, 0, 0]);
    let holes = matte(0.0, 0.0, 0.0).with_base_color_texture(holes);
    let holes = holes.with_alpha_cutoff(0.5);
    let seen = just_outside(|scene| wall(scene, holes), lamp()).expect("a GPU");
    assert!(seen > 0.99, "{seen} of the glow comes through the holes");
}

// REQ-RND-106, criterion 4
#[test]
fn req_rnd_106_only_the_parts_of_a_body_that_glow_do_so_beside_the_picture() {
    let black = plain_picture("edge_black", [0, 0, 0, 255]);
    let lamp = glowing(Vec3::ONE, LIGHT).with_emissive_texture(black);
    let dark = require_gpu!(just_outside(|_| {}, lamp));
    assert!(dark < 0.01, "{dark} of the glow without any light");

    let grey = plain_picture("edge_grey", [188, 188, 188, 255]);
    let lamp = glowing(Vec3::ONE, LIGHT).with_emissive_texture(grey);
    let half = just_outside(|_| {}, lamp).expect("a GPU");
    assert!((0.45..0.55).contains(&half), "{half} of the glow for half");

    let holes = plain_picture("edge_holes", [0, 0, 0, 0]);
    let lamp = glowing(Vec3::ONE, LIGHT).with_base_color_texture(holes);
    let gone = just_outside(|_| {}, lamp.with_alpha_cutoff(0.5)).expect("a GPU");
    assert!(gone < 0.01, "{gone} of the glow of holes");
}

// REQ-RND-106, criterion 4
#[test]
fn req_rnd_106_fog_hides_a_lamp_beside_the_picture_as_it_does_inside() {
    let fog = FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        color: [0.0; 3],
        density: 0.1,
        lit: false,
        ..FogSettings::default()
    };
    let clear = WAY.scene(glowing(Vec3::ONE, LIGHT));
    let mut foggy = WAY.scene(glowing(Vec3::ONE, LIGHT));
    foggy
        .doc
        .spawn("Fog")
        .component("FogSettings", &fog)
        .build();
    let past = WAY.size;
    let [inside, beside] = [-4.0 * past, past].map(|place| {
        let clear = glow_of(&clear, place)?;
        Some(glow_of(&foggy, place)? / clear)
    });
    let (inside, beside) = (require_gpu!(inside), require_gpu!(beside));
    assert!((0.05..0.3).contains(&inside), "{inside} comes through");
    // Beside the picture, only the light above white counts: 12.5 of 100, and not 13.5.
    assert!(
        (beside / inside - 1.0).abs() < 0.12,
        "{inside} comes through inside, and {beside} beside the picture"
    );
}

/// Pixels that divide evenly into those of every level of the glow.
const EVEN: Way = Way { lines: 576, ..WAY };

// REQ-RND-106, criterion 5
#[test]
fn req_rnd_106_a_lamp_in_the_middle_has_the_same_glow_with_and_without_an_edge() {
    let middle = |edge| {
        let bloom = BloomSettings {
            edge,
            ..BloomSettings::default()
        };
        let mut renderer = EVEN.renderer(bloom)?.swap_remove(1);
        let picture = renderer.render(20).expect("frame should render");
        Some((picture, renderer.frame_counts().draw_calls))
    };
    let (without, draws) = require_gpu!(middle(0.0));
    let (with, same) = middle(BloomSettings::default().edge).expect("a GPU");
    let bytes = without.as_raw().iter().zip(with.as_raw());
    let most = bytes.map(|(a, b)| a.abs_diff(*b)).max();
    assert!(most <= Some(1), "the glow differs by {most:?}");
    assert_eq!(
        same, draws,
        "nothing glows at the edge, so nothing is drawn for it"
    );
}

// REQ-RND-106, criterion 5
#[test]
fn req_rnd_106_at_an_edge_of_0_nothing_is_drawn_beside_the_picture() {
    let draws = |edge| {
        let bloom = BloomSettings {
            edge,
            ..BloomSettings::default()
        };
        let mut renderer = WAY.renderer(bloom)?.swap_remove(1);
        renderer.move_camera(Vec3::ZERO, WAY.turned(WAY.size));
        renderer.run(3).expect("frames should render");
        Some(renderer.frame_counts().draw_calls)
    };
    let without = require_gpu!(draws(0.0));
    let with = draws(BloomSettings::default().edge).expect("a GPU");
    assert_eq!(with, without + 1);
}
