//! Scene building and image measurement helpers.

use std::path::PathBuf;

use crate::gpu_driver;
use vibe_engine::advanced::math::camera::rh::proj::directx;
use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::math::{Mat4, Vec3, Vec4};
use vibe_engine::render::{HeadlessRenderer, TextureCompression, TextureSettings};
use vibe_engine::renderer::{
    CameraExposure, DirectionalLight, LampShadows, Material, Occlusion, QualityTier, Reflections,
    RenderConfig, Skybox, SunShadows,
};
use vibe_engine::scene::SceneBuilderExt;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument};

pub const WIDTH: u32 = 480;
pub const HEIGHT: u32 = 270;
const FOV_DEGREES: f32 = 60.0;
/// The brightness of the light that a scene without a sky gets from all directions.
const EVEN_LIGHT: f32 = 0.2;

/// A test scene with a known camera, so world points can be found in the image.
pub struct TestScene {
    pub doc: SceneDocument,
    pub eye: Vec3,
    pub target: Vec3,
}

impl TestScene {
    /// Creates a scene with only a camera.
    pub fn new(eye: Vec3, target: Vec3) -> Self {
        let mut doc = SceneDocument::new("render test");
        doc.spawn("Camera")
            .position_vec(eye)
            .looking_at(target)
            .camera_perspective(FOV_DEGREES)
            .build();
        Self { doc, eye, target }
    }

    /// Creates a scene with a camera above a large matte grey floor.
    pub fn with_floor(eye: Vec3, target: Vec3) -> Self {
        let mut scene = Self::new(eye, target);
        scene
            .doc
            .spawn_plane()
            .scale(60.0, 1.0, 60.0)
            .material(matte(0.5, 0.5, 0.5))
            .build();
        scene
    }

    /// Gives the camera the exposure `ev100` (REQ-RND-047).
    pub fn exposed(&mut self, ev100: f32) -> &mut Self {
        let exposure = CameraExposure::new(ev100);
        let data = ComponentData::from_value(&exposure).expect("an exposure is data");
        let camera = self.doc.entities.iter_mut().find(|e| e.name == "Camera");
        let camera = camera.expect("the scene has its camera");
        camera.components.insert("CameraExposure".to_string(), data);
        self
    }

    /// Adds a directional light.
    pub fn sun(&mut self, light: DirectionalLight) -> &mut Self {
        self.doc
            .spawn("Sun")
            .component("DirectionalLight", &light)
            .build();
        self
    }

    /// Adds a cube.
    pub fn cube(&mut self, position: Vec3, scale: Vec3, material: Material) -> &mut Self {
        self.doc
            .spawn("Cube")
            .position_vec(position)
            .scale(scale.x, scale.y, scale.z)
            .mesh_cube()
            .material(material)
            .build();
        self
    }

    /// Adds a sphere.
    pub fn sphere(&mut self, position: Vec3, scale: f32, material: Material) -> &mut Self {
        self.doc
            .spawn("Sphere")
            .position_vec(position)
            .uniform_scale(scale)
            .mesh_sphere()
            .material(material)
            .build();
        self
    }

    /// Renders the scene, or returns `None` if there is no GPU to test on.
    pub fn shoot(&self, name: &str, config: &RenderConfig, frames: u32) -> Option<Shot> {
        let mut renderer = self.renderer(config)?;
        Some(self.shoot_with(&mut renderer, name, frames))
    }

    /// Creates a renderer for the scene, or `None` if there is no GPU.
    pub fn renderer(&self, config: &RenderConfig) -> Option<HeadlessRenderer> {
        self.renderer_with(config, TextureCompression::default())
    }

    /// The same, with a chosen encoder for textures. Compressed textures are not kept
    /// in files, so that every run tests the encoder.
    pub fn renderer_with(
        &self,
        config: &RenderConfig,
        compression: TextureCompression,
    ) -> Option<HeadlessRenderer> {
        let textures = TextureSettings {
            compression,
            folder: None,
            ..Default::default()
        };
        let (doc, config) = (self.doc.clone(), self.with_light(config));
        gpu_driver::open(|| HeadlessRenderer::with_textures(doc, config, &textures, WIDTH, HEIGHT))
    }

    /// Gives the scene the sky that every game has. Without it, or a sky of its own, the scene
    /// has an even light and a black background.
    pub fn sky(&mut self) -> &mut Self {
        let sky = self.doc.spawn("Sky");
        sky.component("Skybox", &Skybox::procedural()).build();
        self
    }

    /// The configuration with an even light, for a scene without a sky. Most tests do not look
    /// at the sky, and drawing its maps takes longer on a software driver than all the rest.
    pub fn with_light(&self, config: &RenderConfig) -> RenderConfig {
        let mut config = config.clone();
        let has_sky = |entity: &EntityData| entity.components.contains_key("Skybox");
        if !self.doc.entities.iter().any(has_sky) {
            config.debug.uniform_sky.get_or_insert(EVEN_LIGHT);
        }
        config
    }

    /// Where a world position lands in a picture of any size, in pixels from its top left
    /// corner: also outside the picture.
    pub fn on_screen(&self, world: Vec3, width: u32, height: u32) -> (f32, f32) {
        let view = look_at_mat4(self.eye, self.target, Vec3::Y);
        let aspect = width as f32 / height as f32;
        let projection = directx::perspective(FOV_DEGREES.to_radians(), aspect, 0.1, 1000.0);
        let ndc = (projection * view).project_point3(world);
        (
            (ndc.x * 0.5 + 0.5) * width as f32,
            (0.5 - ndc.y * 0.5) * height as f32,
        )
    }

    /// The place on the ground, at a height of 0, in the middle of a pixel of a picture.
    pub fn ground_at(&self, x: u32, y: u32) -> Vec3 {
        let view = look_at_mat4(self.eye, self.target, Vec3::Y);
        let aspect = WIDTH as f32 / HEIGHT as f32;
        let projection = directx::perspective(FOV_DEGREES.to_radians(), aspect, 0.1, 1000.0);
        let right = ((x as f32 + 0.5) / WIDTH as f32 * 2.0 - 1.0) / projection.x_axis.x;
        let up = (1.0 - (y as f32 + 0.5) / HEIGHT as f32 * 2.0) / projection.y_axis.y;
        let along = view.inverse().transform_vector3(Vec3::new(right, up, -1.0));
        self.eye - along * (self.eye.y / along.y)
    }

    /// Returns the pixel of a world position in a picture of any size.
    pub fn pixel(&self, world: Vec3, width: u32, height: u32) -> (u32, u32) {
        let (x, y) = self.on_screen(world, width, height);
        (x as u32, y as u32)
    }

    /// Renders with an existing renderer and saves the image for review.
    pub fn shoot_with(&self, renderer: &mut HeadlessRenderer, name: &str, frames: u32) -> Shot {
        let image = renderer.render(frames).expect("frame should render");
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("../render-tests");
        std::fs::create_dir_all(&dir).expect("create image directory");
        image
            .save(dir.join(format!("{name}.png")))
            .expect("save image");

        let view = look_at_mat4(self.eye, self.target, Vec3::Y);
        let aspect = WIDTH as f32 / HEIGHT as f32;
        let projection = directx::perspective(FOV_DEGREES.to_radians(), aspect, 0.1, 1000.0);
        Shot {
            image,
            view_proj: projection * view,
        }
    }
}

/// A rendered image that can be measured at world positions.
pub struct Shot {
    pub image: image::RgbaImage,
    view_proj: Mat4,
}

impl Shot {
    /// Returns the pixel a world position lands on.
    pub fn pixel(&self, world: Vec3) -> (u32, u32) {
        let ndc = self.view_proj.project_point3(world);
        assert!(
            ndc.x.abs() < 1.0 && ndc.y.abs() < 1.0 && ndc.z > 0.0,
            "test point {world} is off screen"
        );
        (
            ((ndc.x * 0.5 + 0.5) * WIDTH as f32) as u32,
            ((0.5 - ndc.y * 0.5) * HEIGHT as f32) as u32,
        )
    }

    /// The pixel of a world position, if it lies in the picture, away from its border.
    pub fn pixel_inside(&self, world: Vec3) -> Option<(u32, u32)> {
        let ndc = self.view_proj.project_point3(world);
        let inside = ndc.x.abs() < 0.98 && ndc.y.abs() < 0.98 && ndc.z > 0.0 && ndc.z < 1.0;
        inside.then(|| self.pixel(world))
    }

    /// Average colour (0..1) of a 5x5 block around a pixel.
    pub fn color_at(&self, x: u32, y: u32) -> Vec3 {
        let mut sum = Vec3::ZERO;
        let mut count = 0.0;
        for py in y.saturating_sub(2)..=(y + 2).min(HEIGHT - 1) {
            for px in x.saturating_sub(2)..=(x + 2).min(WIDTH - 1) {
                let p = self.image.get_pixel(px, py).0;
                sum += Vec3::new(f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
                count += 255.0;
            }
        }
        sum / count
    }

    /// Average colour around a world position.
    pub fn color(&self, world: Vec3) -> Vec3 {
        let (x, y) = self.pixel(world);
        self.color_at(x, y)
    }

    /// Average brightness around a world position.
    pub fn luma(&self, world: Vec3) -> f32 {
        luma(self.color(world))
    }

    /// Number of pixels that clearly differ between two images.
    pub fn changed_pixels(&self, other: &Self) -> usize {
        self.image
            .pixels()
            .zip(other.image.pixels())
            .filter(|(a, b)| a.0[1].abs_diff(b.0[1]) > 8)
            .count()
    }

    /// Mean absolute difference per channel (0..1) between two images.
    pub fn difference(&self, other: &Self) -> f32 {
        let total: f32 = self
            .image
            .as_raw()
            .iter()
            .zip(other.image.as_raw())
            .map(|(a, b)| f32::from(a.abs_diff(*b)))
            .sum();
        total / (self.image.as_raw().len() as f32 * 255.0)
    }
}

pub fn luma(color: Vec3) -> f32 {
    color.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

pub fn matte(r: f32, g: f32, b: f32) -> Material {
    Material {
        base_color: Vec4::new(r, g, b, 1.0),
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    }
}

pub fn mirror(color: Vec3) -> Material {
    Material {
        base_color: color.extend(1.0),
        metallic: 1.0,
        roughness: 0.05,
        ..Default::default()
    }
}

pub fn glowing(color: Vec3, intensity: f32) -> Material {
    Material {
        emissive: color,
        emissive_intensity: intensity,
        ..matte(0.0, 0.0, 0.0)
    }
}

/// A white light shining down at an angle.
pub fn sun_light() -> DirectionalLight {
    DirectionalLight::new(Vec3::new(-0.5, -1.0, -0.3).normalize(), Vec3::ONE).with_intensity(2.0)
}

/// Turns on the shadows of the sun and of lamps, with the settings of the high tier.
pub fn cast_shadows(config: &mut RenderConfig) {
    config.sun_shadows = SunShadows::of(QualityTier::High);
    config.lamp_shadows = LampShadows::of(QualityTier::High);
}

/// Ambient occlusion and reflections on the screen, with the settings of the medium tier,
/// if `on`; the default configuration otherwise.
pub fn screen_effects(on: bool) -> RenderConfig {
    if !on {
        return RenderConfig::default();
    }
    RenderConfig {
        occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
        reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
        ..Default::default()
    }
}

/// Writes a two-colour texture (left half, right half) and returns its path.
pub fn split_texture(name: &str, left: [u8; 4], right: [u8; 4]) -> String {
    let image = image::RgbaImage::from_fn(64, 64, |x, _| {
        image::Rgba(if x < 32 { left } else { right })
    });
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
    image.save(&path).expect("save texture");
    path.to_string_lossy().into_owned()
}

/// Returns early from a test when there is no GPU.
macro_rules! require_gpu {
    ($shot:expr) => {
        match $shot {
            Some(value) => value,
            None => return,
        }
    };
}
pub(crate) use require_gpu;

/// Shows the light that bounces as it was measured, without the small steps of REQ-RND-105: for
/// tests of what the probes have found after a number of frames.
pub fn show_bounced_light_at_once(renderer: &mut HeadlessRenderer) {
    let at_once = vibe_engine::renderer::SceneBouncedLight {
        largest_step: 0.0,
        ..Default::default()
    };
    renderer.world_mut().insert_resource(at_once);
}
