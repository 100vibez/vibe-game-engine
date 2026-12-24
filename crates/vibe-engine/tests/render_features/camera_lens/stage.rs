//! A dark scene with a few lamps, seen through a lens.

use crate::common::*;
use crate::gpu_driver;
use vibe_engine::ecs::With;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    Camera, DirectionalLight, LensSettings, Material, RenderConfig, Smoothing, Tonemapping,
};
use vibe_engine::scene::ComponentData;

/// The vertical view of the camera, in degrees.
pub const VIEW: f32 = 40.0;
/// The light of a lamp.
pub const BRIGHT: f32 = 400.0;

/// A lens that is focused at `focus_distance`.
pub fn lens(focus_distance: f32, aperture: f32) -> CameraLens {
    CameraLens {
        focus_distance,
        aperture,
        ..CameraLens::default()
    }
}

pub fn config(smoothing: Smoothing) -> RenderConfig {
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    config.tonemapping = Tonemapping::None;
    config.smoothing = smoothing;
    config
}

/// The dark, with a camera at the origin that looks along -Z.
pub fn dark() -> TestScene {
    let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let camera = Camera::perspective(VIEW, 0.05, 200.0);
    set(&mut scene, "Camera", &camera);
    scene
}

/// Puts a component onto the camera of `scene`.
pub fn set<T: serde::Serialize>(scene: &mut TestScene, name: &str, value: &T) {
    let data = ComponentData::from_value(value).expect("a component is data");
    let camera = scene.doc.entities.iter_mut().find(|e| e.name == "Camera");
    let camera = camera.expect("the scene has its camera");
    camera.components.insert(name.to_owned(), data);
}

pub fn seen_through(mut scene: TestScene, lens: &CameraLens) -> TestScene {
    set(&mut scene, "CameraLens", lens);
    scene
}

/// How large a pixel is at `distance` metres, for a picture of `height` pixels.
pub fn pixel_at(distance: f32, height: u32) -> f32 {
    2.0 * distance * (VIEW / 2.0).to_radians().tan() / height as f32
}

/// The diameter of the disc of a point, as a part of the height of the picture.
pub fn expected(lens: &CameraLens, distance: f32) -> f32 {
    let settings = LensSettings {
        focus_distance: lens.focus_distance,
        aperture: lens.aperture,
        largest_blur: lens.largest_blur,
    };
    let projection = Camera::perspective(VIEW, 0.05, 200.0).projection_matrix(1.5);
    settings.blur(&projection).diameter_at(distance)
}

/// The same for a sprite, whose limit is three times as large.
pub fn expected_of_sprite(lens: &CameraLens, distance: f32) -> f32 {
    let mut free = *lens;
    free.largest_blur = 0.08;
    let limit = 3.0 * lens.largest_blur;
    let near = expected(&free, distance);
    // `diameter_at` has a limit of its own, which nothing in these tests reaches from below.
    assert!(near < 0.08, "a nearer sprite than this helper can tell");
    near.min(limit)
}

pub fn lamp() -> Material {
    glowing(Vec3::ONE, BRIGHT)
}

/// The light of a picture, green only.
pub struct Light {
    pub width: usize,
    pub pixels: Vec<f32>,
}

impl Light {
    pub fn sum(&self) -> f32 {
        self.pixels.iter().sum()
    }

    pub fn at(&self, x: usize, y: usize) -> f32 {
        self.pixels[y * self.width + x]
    }

    /// The diameter of a circle with as many pixels as are brighter than `level`.
    pub fn diameter(&self, level: f32) -> f32 {
        let count = self.pixels.iter().filter(|&&light| light > level).count();
        2.0 * (count as f32 / std::f32::consts::PI).sqrt()
    }

    /// The mean light of a square of `side` pixels around a place of the picture.
    pub fn around(&self, x: usize, y: usize, side: usize) -> f32 {
        let rows = y - side / 2..y - side / 2 + side;
        let columns = || x - side / 2..x - side / 2 + side;
        let sum: f32 = rows
            .flat_map(|y| columns().map(move |x| (x, y)))
            .map(|(x, y)| self.at(x, y))
            .sum();
        sum / (side * side) as f32
    }

    /// The largest difference between two pixels at the same place.
    pub fn apart(&self, other: &Self) -> f32 {
        let pairs = self.pixels.iter().zip(&other.pixels);
        pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    }
}

pub fn open(
    scene: &TestScene,
    config: &RenderConfig,
    (width, height): (u32, u32),
) -> Option<HeadlessRenderer> {
    gpu_driver::open(|| HeadlessRenderer::new(scene.doc.clone(), config.clone(), width, height))
}

pub fn light_of(renderer: &mut HeadlessRenderer, frames: u32) -> Light {
    let picture = renderer.render_hdr(frames).expect("a frame is drawn");
    Light {
        width: picture.width() as usize,
        pixels: picture.pixels().map(|pixel| pixel.0[1]).collect(),
    }
}

/// Changes the lens of the running scene.
pub fn change(renderer: &mut HeadlessRenderer, change: impl Fn(&mut CameraLens)) {
    let world = renderer.world_mut();
    let mut lenses = world.query_filtered::<&mut CameraLens, With<Camera>>();
    for mut lens in lenses.iter_mut(world) {
        change(&mut lens);
    }
}
