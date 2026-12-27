//! The film grain and the vignette that a scene sets (REQ-RND-101, ADR-0180).

mod grain;
mod off;
mod vignette;

use image::RgbaImage;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    DirectionalLight, RenderConfig, SceneDithering, SceneFilm, SceneSharpening, Smoothing,
    Tonemapping,
};

use crate::common::*;

const NOTHING: SceneFilm = SceneFilm {
    grain: 0.0,
    grain_size: 1.0,
    vignette: 0.0,
    dithering: SceneDithering::AsProject,
    sharpening: SceneSharpening::AsProject,
    sharpness: 0.0,
};
const GRAIN: SceneFilm = SceneFilm {
    grain: 1.0,
    ..NOTHING
};

/// The light that the display shows as `value` of 255.
fn light_of(value: f32) -> f32 {
    let value = value / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The picture is the light itself.
pub(crate) fn plain() -> RenderConfig {
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    config.tonemapping = Tonemapping::None;
    config.smoothing = Smoothing::None;
    config
}

/// A wall that shows as the grey `value` of 255 and fills the picture.
pub(crate) fn wall(value: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let size = Vec3::new(60.0, 60.0, 0.2);
    scene.cube(Vec3::ZERO, size, glowing(Vec3::splat(light_of(value)), 1.0));
    scene
}

/// The next picture with `film`.
fn with(renderer: &mut HeadlessRenderer, film: SceneFilm) -> RgbaImage {
    renderer.world_mut().insert_resource(film);
    renderer.render(1).expect("frame should render")
}

/// Green, less that of `plain` at the same pixel.
struct Difference {
    width: usize,
    values: Vec<f32>,
}

impl Difference {
    fn of(picture: &RgbaImage, plain: &RgbaImage) -> Self {
        assert_eq!(picture.dimensions(), plain.dimensions());
        let green =
            |(a, b): (&image::Rgba<u8>, &image::Rgba<u8>)| f32::from(a[1]) - f32::from(b[1]);
        Self {
            width: picture.width() as usize,
            values: picture.pixels().zip(plain.pixels()).map(green).collect(),
        }
    }

    fn mean(&self) -> f32 {
        self.values.iter().sum::<f32>() / self.values.len() as f32
    }

    fn spread(&self) -> f32 {
        let mean = self.mean();
        let squares: f32 = self.values.iter().map(|v| (v - mean).powi(2)).sum();
        (squares / self.values.len() as f32).sqrt()
    }

    /// How alike the pixels are to those of `other` that are `right` and `down` of them, from
    /// -1 to 1.
    fn alike(&self, other: &Self, right: usize, down: usize) -> f32 {
        let (width, height) = (self.width, self.values.len() / self.width);
        let mut sum = 0.0;
        for y in 0..height - down {
            let a = &self.values[y * width..][..width - right];
            let b = &other.values[(y + down) * width + right..][..width - right];
            sum += a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        }
        let count = ((height - down) * (width - right)) as f32;
        sum / count / (self.spread() * other.spread()).max(1e-6)
    }
}
