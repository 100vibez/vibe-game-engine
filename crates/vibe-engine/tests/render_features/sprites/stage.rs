//! A world in which a unit is a pixel of the screen, and what is measured of the sprites in it.

use std::io::Cursor;

use image::{Rgba, RgbaImage};
use vibe_engine::assets::ImportSettings;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::{HeadlessRenderer, TextureCompression};
use vibe_engine::renderer::{Camera, RenderConfig, Sprite, Tonemapping};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::*;
use crate::texture_settings::{reader, vmeta, File};

/// A view in which a unit of the world at Z = 0 is a pixel of the screen, and (0, 0) is the
/// corner between the four pixels in the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Without perspective.
    Flat,
    /// With perspective.
    Deep,
}

pub const VIEWS: [View; 2] = [View::Flat, View::Deep];

pub const RED: [u8; 3] = [255, 0, 0];
pub const GREEN: [u8; 3] = [0, 255, 0];
pub const BLUE: [u8; 3] = [0, 0, 255];

impl View {
    const FOV: f32 = 60.0;

    pub fn distance(self) -> f32 {
        let half = (Self::FOV * 0.5).to_radians();
        HEIGHT as f32 * 0.5 / half.tan()
    }

    pub fn eye(self) -> Vec3 {
        Vec3::new(0.0, 0.0, self.distance())
    }

    fn camera(self) -> Camera {
        let aspect = WIDTH as f32 / HEIGHT as f32;
        match self {
            Self::Flat => Camera::orthographic(HEIGHT as f32, 0.1, 1000.0),
            Self::Deep => Camera::perspective(Self::FOV, aspect, 0.1, 1000.0),
        }
    }
}

/// A frame that shows the colours of a picture as they are stored.
pub fn plain() -> RenderConfig {
    RenderConfig {
        tonemapping: Tonemapping::None,
        ..Default::default()
    }
}

/// A picture file.
pub fn picture(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let image = RgbaImage::from_fn(width, height, |x, y| Rgba(pixel(x, y)));
    let mut bytes = Cursor::new(Vec::new());
    let format = image::ImageFormat::Png;
    image.write_to(&mut bytes, format).expect("encode image");
    bytes.into_inner()
}

/// A picture with the settings that pixel art needs.
pub fn pixel_art([name, settings]: [&'static str; 2], bytes: Vec<u8>) -> [File; 2] {
    let import = ImportSettings {
        generate_mips: Some(false),
        ..crate::texture_settings::nearest()
    };
    [(name, bytes), (settings, vmeta(import))]
}

/// A black world that the camera sees from +Z.
pub struct Stage {
    pub scene: TestScene,
    pub renderer: HeadlessRenderer,
    name: String,
}

impl Stage {
    pub fn new(view: View, files: &[File]) -> Option<Self> {
        Self::with(view, files, &plain())
    }

    pub fn with(view: View, files: &[File], config: &RenderConfig) -> Option<Self> {
        let mut scene = TestScene {
            doc: SceneDocument::new("sprites"),
            eye: view.eye(),
            target: Vec3::ZERO,
        };
        let eye = scene.doc.spawn("Camera").position_vec(view.eye());
        eye.camera(view.camera()).build();
        let mut config = config.clone();
        config.debug.uniform_sky = Some(0.0);
        let mut renderer = scene.renderer_with(&config, TextureCompression::Off)?;
        renderer.world_mut().insert_resource(reader(files));
        let thread = std::thread::current();
        let test = thread.name().unwrap_or("sprites");
        let test = test.rsplit("::").next().unwrap_or(test);
        Some(Self {
            scene,
            renderer,
            name: format!("{test}_{view:?}"),
        })
    }

    pub fn add(&mut self, sprite: Sprite, transform: Transform) -> Entity {
        self.renderer.world_mut().spawn((sprite, transform))
    }

    /// Draws a frame, and returns the finished picture. It is also written to a file.
    pub fn shoot(&mut self) -> Screen {
        let shot = self.scene.shoot_with(&mut self.renderer, &self.name, 1);
        Screen(shot.image)
    }

    /// The picture with one sprite alone.
    pub fn alone(&mut self, sprite: Sprite, transform: Transform) -> Screen {
        let entity = self.add(sprite, transform);
        let screen = self.shoot();
        assert!(self.renderer.world_mut().despawn(entity));
        screen
    }
}

pub fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_position(Vec3::new(x, y, z))
}

/// A picture of the screen, measured from its middle as the world is.
#[derive(PartialEq)]
pub struct Screen(pub RgbaImage);

impl Screen {
    /// The colour of the pixel that holds a point of the world at Z = 0.
    pub fn at(&self, x: f32, y: f32) -> [u8; 3] {
        let right = (x + WIDTH as f32 * 0.5).floor() as u32;
        let down = (HEIGHT as f32 * 0.5 - y).floor() as u32;
        let [r, g, b, _] = self.0.get_pixel(right, down).0;
        [r, g, b]
    }

    /// Checks a colour, up to the rounding of a channel.
    #[track_caller]
    pub fn shows(&self, [x, y]: [f32; 2], expected: [u8; 3], what: &str) {
        let found = self.at(x, y);
        assert!(
            is_near(found, expected, 1),
            "{what} at ({x}, {y}): {found:?}, not {expected:?}"
        );
    }

    /// The pixels that are not black: left, top, right and bottom edge, as the world counts.
    pub fn extent(&self) -> Option<[f32; 4]> {
        let seen = self.0.enumerate_pixels();
        let seen = seen.filter(|(.., pixel)| pixel.0[..3].iter().any(|value| *value > 4));
        seen.map(|(x, y, _)| {
            let left = x as f32 - WIDTH as f32 * 0.5;
            let top = HEIGHT as f32 * 0.5 - y as f32;
            [left, top, left + 1.0, top - 1.0]
        })
        .reduce(|a, b| {
            let (left, top) = (a[0].min(b[0]), a[1].max(b[1]));
            [left, top, a[2].max(b[2]), a[3].min(b[3])]
        })
    }

    /// The largest value of a channel.
    pub fn brightest(&self, channel: usize) -> u8 {
        let values = self.0.pixels().map(|pixel| pixel.0[channel]);
        values.max().expect("a picture has pixels")
    }
}

pub fn is_near(a: [u8; 3], b: [u8; 3], most: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= most)
}

/// The value in sRGB of a part of the light, from 0 to 1.
pub fn srgb(light: f32) -> u8 {
    let value = if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    };
    (value * 255.0).round() as u8
}

/// The light of a value in sRGB.
pub fn light(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}
