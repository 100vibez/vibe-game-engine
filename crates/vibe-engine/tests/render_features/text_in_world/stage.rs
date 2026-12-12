//! A black world with texts in it, and what is measured of them.

use image::{Rgba32FImage, RgbaImage};

use crate::common::*;
use crate::text_on_screen::screen::Ink;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{RenderConfig, Smoothing};

/// How far the camera is from the middle of the world.
pub const DISTANCE: f32 = 5.0;

/// How many pixels a unit of the world has at a distance from the camera.
pub fn pixels_at(distance: f32) -> f32 {
    HEIGHT as f32 * 0.5 / 30.0_f32.to_radians().tan() / distance
}

pub fn smoothing(smoothing: Smoothing) -> RenderConfig {
    RenderConfig {
        smoothing,
        ..Default::default()
    }
}

/// White text that shines as bright as white, so that the light of a pixel on black is the part
/// of it that the text covers.
pub fn white(text: &str, size: f32) -> TextInWorld {
    TextInWorld::new(text)
        .with_look(TextLook::new(size))
        .shining(1.0)
}

/// The camera looks from +Z at the middle of a world in which nothing has light.
pub struct Stage {
    pub scene: TestScene,
    pub renderer: HeadlessRenderer,
}

impl Stage {
    pub fn new(config: &RenderConfig) -> Option<Self> {
        Self::of(
            TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO),
            config,
        )
    }

    /// The same with a scene of its own, under a black sky.
    pub fn of(scene: TestScene, config: &RenderConfig) -> Option<Self> {
        let mut config = config.clone();
        config.debug.uniform_sky = Some(0.0);
        let renderer = scene.renderer(&config)?;
        Some(Self { scene, renderer })
    }

    pub fn add(&mut self, text: TextInWorld, transform: Transform) -> Entity {
        self.renderer.world_mut().spawn((text, transform))
    }

    pub fn look_from(&mut self, eye: Vec3) {
        self.renderer.move_camera(eye, looking(eye));
    }

    /// Draws a frame, and returns its light before exposure and tone mapping.
    pub fn light(&mut self) -> Light {
        Light(self.renderer.render_hdr(1).expect("a frame should render"))
    }

    /// Draws a frame, and returns the finished picture.
    pub fn picture(&mut self) -> RgbaImage {
        self.renderer.render(1).expect("a frame should render")
    }

    /// The light of a text that is the only one.
    pub fn alone(&mut self, text: TextInWorld, transform: Transform) -> Light {
        let entity = self.add(text, transform);
        let light = self.light();
        assert!(self.renderer.world_mut().despawn(entity));
        light
    }

    /// Writes the picture of the next frame to a file for review.
    pub fn save(&mut self, name: &str) {
        let name = format!("world_text_{name}");
        self.scene.shoot_with(&mut self.renderer, &name, 1);
    }
}

/// The rotation of a camera that looks at the middle of the world.
pub fn looking(eye: Vec3) -> Quat {
    let view =
        vibe_engine::advanced::math::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
    Quat::from_mat4(&view.inverse())
}

/// The light of a picture.
pub struct Light(pub Rgba32FImage);

impl Light {
    /// The green light of a pixel.
    pub fn at(&self, x: u32, y: u32) -> f32 {
        self.0.get_pixel(x, y).0[1]
    }

    /// The green light of each pixel.
    pub fn green(&self) -> impl Iterator<Item = f32> + '_ {
        self.0.pixels().map(|pixel| pixel.0[1])
    }

    pub fn sum(&self) -> f32 {
        self.green().sum()
    }

    /// The pixels that have light.
    pub fn seen(&self) -> Option<Ink> {
        let pixels = self.0.enumerate_pixels();
        let seen = pixels.filter(|(.., pixel)| pixel.0[..3].iter().any(|light| *light > 0.05));
        Ink::around(seen.map(|(x, y, _)| (x, y)))
    }

    pub fn ink(&self) -> Ink {
        self.seen().expect("the text is seen")
    }

    /// The sum of the differences of the green light of two pictures.
    pub fn off(&self, other: &Self) -> f32 {
        let pairs = self.green().zip(other.green());
        pairs.map(|(a, b)| (a - b).abs()).sum()
    }
}
