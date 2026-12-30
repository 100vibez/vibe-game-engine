//! The glow of a lamp that leaves the picture or comes into it (REQ-RND-106, ADR-0187).

use crate::common::*;
use crate::gpu_driver;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    Bloom, BloomSettings, DirectionalLight, Material, RenderConfig, Smoothing, Tonemapping,
};
use vibe_engine::scene::SceneBuilderExt;

mod air;
mod behind;
mod bodies;
mod cases;
mod cost;
mod even;
mod kept;
mod limit;
mod long;
mod sides;
mod still;
mod sun;
mod thin;
mod through;

/// How far the lamp is from the camera, in metres.
const DISTANCE: f32 = 20.0;
/// How many times brighter than white it is.
const LIGHT: f32 = 100.0;

/// The exposure of the pictures, in stops. With the tone curve that [`linear`] turns back, a picture
/// of 8 bits holds the middle of a glow and its far parts.
const STOPS: f32 = -3.0;

/// The way of a lamp across an edge of the picture.
#[derive(Debug, Clone, Copy)]
struct Way {
    /// Lines of the picture.
    lines: u32,
    /// How wide the lamp is, in pixels.
    size: f32,
    /// How far it moves in each frame, in pixels.
    step: f32,
    /// Over the upper edge, and not the right one.
    up: bool,
    /// The vertical field of view, in degrees.
    view: f32,
    /// How many times as wide as high the picture is.
    across: f32,
    smoothing: Smoothing,
}

/// A lamp that is large enough to cover all samples of its pixels.
const WAY: Way = Way {
    lines: 540,
    size: 12.0,
    step: 1.0,
    up: false,
    view: 60.0,
    across: 16.0 / 9.0,
    smoothing: Smoothing::Temporal,
};

/// A lamp that crosses the edge, in a square picture with the same angle at its side as [`WAY`]. It
/// has little more than half the pixels, and these ways take hundreds of frames.
const ACROSS: Way = Way {
    view: 90.0,
    across: 1.0,
    ..WAY
};

/// A lamp that goes out within a few frames where nothing beside the picture counts.
const SMALL: Way = Way {
    size: 4.0,
    ..ACROSS
};

impl Way {
    /// Pixels between the middle of the picture and a place at an angle of 45 degrees.
    fn focal(self) -> f32 {
        self.lines as f32 / 2.0 / (self.view / 2.0).to_radians().tan()
    }

    fn half(self) -> f32 {
        let height = self.lines as f32 / 2.0;
        if self.up {
            height
        } else {
            height * self.across
        }
    }

    fn width(self) -> u32 {
        (self.lines as f32 * self.across).round() as u32
    }

    /// The same without a smoothing over time. For what holds in each frame by itself, such as what
    /// hides a lamp: the light needs no frames to settle.
    fn in_each_frame(self) -> Self {
        let smoothing = Smoothing::None;
        Self { smoothing, ..self }
    }

    /// Frames until the light of a scene that stays is all there.
    fn settling(self) -> u32 {
        match self.smoothing {
            Smoothing::Temporal => 40,
            _ => 1,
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

    /// The dark, without a lamp.
    fn dark(self) -> TestScene {
        let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
        scene.doc.entities.clear();
        let camera = scene.doc.spawn("Camera").position_vec(Vec3::ZERO);
        let camera = camera.looking_at(Vec3::NEG_Z);
        camera.camera_perspective(self.view).build();
        scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
        scene
    }

    /// The lamp straight ahead in the dark. The camera turns, and the lamp stays.
    fn scene(self, lamp: Material) -> TestScene {
        let mut scene = self.dark();
        let size = self.size / self.focal() * DISTANCE;
        scene.sphere(Vec3::NEG_Z * DISTANCE, size, lamp);
        scene
    }

    fn renderer(self, bloom: BloomSettings) -> Option<HeadlessRenderer> {
        self.renderer_of(&self.scene(glowing(Vec3::ONE, LIGHT)), bloom)
    }

    fn renderer_of(self, scene: &TestScene, bloom: BloomSettings) -> Option<HeadlessRenderer> {
        self.renderer_with(scene, bloom, |_| {})
    }

    fn renderer_with(
        self,
        scene: &TestScene,
        bloom: BloomSettings,
        change: impl FnOnce(&mut RenderConfig),
    ) -> Option<HeadlessRenderer> {
        let mut config = RenderConfig::default();
        config.debug.uniform_sky = Some(0.0);
        config.tonemapping = Tonemapping::Reinhard;
        config.bloom = Bloom::Glow(bloom);
        config.smoothing = self.smoothing;
        config.output.exposure = STOPS;
        change(&mut config);
        gpu_driver::open(|| {
            HeadlessRenderer::new(scene.doc.clone(), config.clone(), self.width(), self.lines)
        })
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

/// The light that a value of a picture without a tone curve stands for.
fn linear(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The light that a value of a picture of [`Way::renderer`] stands for.
fn light_of(value: u8) -> f32 {
    assert!(value < 250, "dark enough");
    let shown = linear(value);
    shown / (1.0 - shown) / STOPS.exp2()
}

/// All light in the next frame, read in green.
fn sum(view: &mut HeadlessRenderer) -> f32 {
    let picture = view.render(1).expect("frame should render");
    picture.pixels().map(|pixel| light_of(pixel.0[1])).sum()
}

/// The same in red, green and blue.
fn sums(view: &mut HeadlessRenderer) -> [f32; 3] {
    let picture = view.render(1).expect("frame should render");
    [0, 1, 2].map(|c| picture.pixels().map(|pixel| light_of(pixel.0[c])).sum())
}

fn turn(view: &mut HeadlessRenderer, turned: Quat) {
    view.move_camera(Vec3::ZERO, turned);
}

/// The light of the glow in each frame, while the lamp is at one of `places` after the other. The
/// light of the first place has had the time to settle.
fn glow(way: Way, view: &mut HeadlessRenderer, places: &[f32]) -> Vec<f32> {
    glow_read(way, view, places, sum)
}

/// The same, with the light of each frame as `read` finds it.
fn glow_read<T>(
    way: Way,
    view: &mut HeadlessRenderer,
    places: &[f32],
    read: fn(&mut HeadlessRenderer) -> T,
) -> Vec<T> {
    turn(view, way.turned(places[0]));
    view.run(way.settling()).expect("frames should render");
    let light = places.iter().map(|outside| {
        turn(view, way.turned(*outside));
        read(view)
    });
    light.collect()
}

/// The light of the glow on the way over `places` and back.
fn out_and_back(way: Way, view: &mut HeadlessRenderer, places: &[f32]) -> [Vec<f32>; 2] {
    let back = places.iter().rev();
    let both: Vec<f32> = places.iter().chain(back).copied().collect();
    let mut out = glow(way, view, &both);
    let back = out.split_off(places.len());
    [out, back]
}

/// The largest change from one frame to the next, as a part of the most light.
fn largest_step(light: &[f32]) -> f32 {
    let most = light.iter().copied().fold(0.0, f32::max);
    let steps = light.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    steps.fold(0.0, f32::max) / most
}

/// The light of the glow on the way out and on the way in, each with the places of the lamp.
fn both_ways(way: Way, view: &mut HeadlessRenderer) -> [(&'static str, Vec<f32>, Vec<f32>); 2] {
    let places = way.places();
    let [out, into] = out_and_back(way, view, &places);
    let back: Vec<f32> = places.iter().rev().copied().collect();
    [("out", places, out), ("in", back, into)]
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
    views_go_evenly(way, way.renderer(only_glow()), (MOST_AT_ONCE, 0.3));
}

/// The same with a renderer of `way`. The glow changes by at most `most` of it in a frame, and
/// at least `left` of it stays when the lamp has just left.
fn views_go_evenly(way: Way, view: Option<HeadlessRenderer>, (most, least): (f32, f32)) {
    let mut view = require_gpu!(view);
    for (name, places, light) in both_ways(way, &mut view) {
        let step = largest_step(&light);
        // At the side of the picture, a ball is seen wider than in the middle.
        let past = way.size + 1.0;
        let [inside, just_out] = [-past, past].map(|place| at(&places, &light, place));
        let far = at(&places, &light, 1e6);
        let left = just_out / inside;
        println!("{way:?}, {name}: at once {step:.3}, just out {left:.3}");
        assert!(step <= most, "{way:?}, {name}: {step} of the glow at once");
        assert!(
            left >= least,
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
        ..ACROSS
    };
    goes_evenly(twice);
}

// REQ-RND-106, criteria 1 and 2: a lamp that is on both sides of the edge for many frames.
#[test]
fn req_rnd_106_a_large_lamp_goes_over_the_edge_evenly() {
    let large = Way {
        size: 60.0,
        step: 4.0,
        ..ACROSS
    };
    let mut views = require_gpu!(large.renderer(only_glow()));
    let [(name, places, light), _] = both_ways(large, &mut views);
    let step = largest_step(&light);
    assert!(
        step <= 1.5 * 4.0 / 60.0,
        "{name}: {step} of the glow at once"
    );
    assert!(at(&places, &light, 1e6) <= 0.01 * at(&places, &light, -large.size));
}

// REQ-RND-106, criterion 3: a lamp of a few pixels goes out in one frame without the repair, and
// has only a few samples in a small picture. Three degrees in a second.
#[test]
fn req_rnd_106_a_small_far_lamp_goes_and_comes_evenly() {
    let small = Way {
        size: 3.0,
        step: 0.8,
        ..ACROSS
    };
    goes_evenly(small);
}
