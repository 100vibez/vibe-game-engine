//! The panel as a scene of the engine.

use std::io::{self, Cursor};
use std::path::Path;

use image::Rgba32FImage;
use vibe_engine::assets::{AssetReader, AssetTypeId, ImportSettings, PictureCompression, VMeta};
use vibe_engine::math::{Quat, UVec2, Vec2, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, Material, Mesh, PrimitiveType, RenderConfig, TextureMapping,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use super::bumps;
use crate::{compare, still};

/// Samples along each side of a pixel in one picture of the reference.
const SCALE: u32 = 16;
/// Samples along each side of a texel that the reference has at least.
const SAMPLES_OF_A_TEXEL: u32 = 8;
/// Frames in which the camera moves by one pixel.
pub const STEPS: u32 = 4;

const PICTURE: &str = "bumps.png";
const PICTURE_SETTINGS: &str = "bumps.png.vmeta";
const ROUGHNESS: &str = "roughness.png";
const ROUGHNESS_SETTINGS: &str = "roughness.png.vmeta";

/// Pixels along each side of the picture.
pub const SIZE: u32 = 128;
/// What the camera sees of the panel, across and down, in metres.
pub const VIEW: f32 = 2.0;
const FOV_DEGREES: f32 = 40.0;
/// Where the light of the sun goes, before it is made length 1.
pub const SUN: Vec3 = Vec3::new(0.10, -0.16, -1.0);
pub const IRRADIANCE: f32 = 100.0;

/// A black panel, so that all light is the highlight of the sun.
pub struct Panel {
    pub roughness: f32,
    /// Texels along each side of a pixel, as a power of two.
    pub distance: i32,
    /// The normal map.
    pub pixels: Vec<u8>,
}

/// What the engine should draw.
pub struct Reference {
    pub frames: Vec<Rgba32FImage>,
    /// What is left because the number of samples is limited: the mean difference between the
    /// two halves of the samples, halved, as a part of the mean light.
    pub noise: f32,
}

impl Panel {
    pub fn new(roughness: f32, slope: f32, distance: i32) -> Self {
        Self {
            roughness,
            distance,
            pixels: bumps::normal_map(slope),
        }
    }

    /// How often the normal map repeats in a metre.
    pub fn repeats(&self) -> f32 {
        let pixels = SIZE as f32 / VIEW;
        pixels * 2.0_f32.powi(self.distance) / bumps::SIDE as f32
    }

    /// The frames as a game draws them, with one sample for each pixel. The roughness is that
    /// of the material.
    pub fn drawn(&self) -> Result<Vec<Rgba32FImage>, String> {
        self.drawn_with(false)
    }

    /// The same with the roughness in a texture, which gets the spread of the normal map in its
    /// smaller sizes (ADR-0098). The texture holds the roughness in 8 bits, and the material
    /// scales it to that of the panel.
    pub fn drawn_with_roughness_texture(&self) -> Result<Vec<Rgba32FImage>, String> {
        self.drawn_with(true)
    }

    fn drawn_with(&self, roughness_texture: bool) -> Result<Vec<Rgba32FImage>, String> {
        let mut renderer = self.renderer(1, roughness_texture)?;
        (0..STEPS)
            .map(|step| light(&mut renderer, 1, moved(step)))
            .collect()
    }

    /// The frames with many samples for each pixel.
    pub fn reference(&self) -> Result<Reference, String> {
        let texels = 2.0_f32.powi(self.distance).ceil() as u32;
        // Pictures along each side, whose samples lie between those of the others.
        let side = (texels * SAMPLES_OF_A_TEXEL).div_ceil(SCALE).max(2);
        let mut renderer = self.renderer(SCALE, false)?;
        let (mut frames, mut noise) = (Vec::new(), 0.0);
        for step in 0..STEPS {
            // Like the two colours of a chess board.
            let mut halves = [empty(), empty()];
            for i in 0..side * side {
                let place = UVec2::new(i % side, i / side);
                let between = (place.as_vec2() + 0.5) / side as f32 - 0.5;
                let part = light(&mut renderer, SCALE, moved(step) + between / SCALE as f32)?;
                add(&mut halves[((place.x + place.y) % 2) as usize], &part);
            }
            let [mut all, other] = halves;
            noise += compare::difference(&all, &other).mean * 0.5 / STEPS as f32;
            add(&mut all, &other);
            for pixel in all.pixels_mut() {
                *pixel = image::Rgba(pixel.0.map(|value| value / (side * side) as f32));
            }
            frames.push(all);
        }
        Ok(Reference { frames, noise })
    }

    /// Draws the panel `scale` times larger. Larger than 1, it reads the full normal map only.
    fn renderer(&self, scale: u32, roughness_texture: bool) -> Result<HeadlessRenderer, String> {
        let side = SIZE * scale;
        let mut config = RenderConfig::default();
        config.debug.uniform_sky = Some(0.0);
        let document = self.document(roughness_texture);
        let mut renderer = HeadlessRenderer::new(document, config, side, side)?;
        let world = renderer.world_mut();
        world.insert_resource(self.reader(scale == 1)?);
        world.insert_resource(AmbientLight {
            color: Vec3::ZERO,
            intensity: 0.0,
        });
        // The first frame waits for the normal map.
        renderer.run(2)?;
        Ok(renderer)
    }

    /// Gives the engine the normal map and the texture of the roughness, without
    /// compression.
    fn reader(&self, smaller_sizes: bool) -> Result<AssetReader, String> {
        let image = image::RgbaImage::from_raw(bumps::SIDE, bumps::SIDE, self.pixels.clone());
        let normals = png(image.ok_or("the normal map has the wrong size")?)?;
        let stored = image::Rgba([0, self.stored_roughness(), 0, 255]);
        let roughness = png(image::RgbaImage::from_pixel(
            bumps::SIDE,
            bumps::SIDE,
            stored,
        ))?;
        let mut settings = VMeta::generate("file", AssetTypeId::Texture2D);
        settings.import = ImportSettings {
            generate_mips: Some(smaller_sizes),
            compression: Some(PictureCompression::None),
            ..Default::default()
        };
        let settings = settings.to_json().map_err(|err| err.to_string())?;
        let settings = settings.into_bytes();
        Ok(AssetReader::new(move |file: &Path| match file.to_str() {
            Some(PICTURE) => Ok(normals.clone()),
            Some(ROUGHNESS) => Ok(roughness.clone()),
            Some(PICTURE_SETTINGS | ROUGHNESS_SETTINGS) => Ok(settings.clone()),
            _ => Err(io::ErrorKind::NotFound.into()),
        }))
    }

    /// The roughness in the 8 bits of a texture.
    fn stored_roughness(&self) -> u8 {
        (self.roughness * 255.0).round() as u8
    }

    fn document(&self, roughness_texture: bool) -> SceneDocument {
        let mut doc = SceneDocument::new("Panel");
        let _ = doc
            .spawn("Camera")
            .position_vec(eye(Vec2::ZERO))
            .camera_perspective(FOV_DEGREES)
            .build();
        let sun = DirectionalLight::new(SUN.normalize(), Vec3::ONE)
            .with_intensity(IRRADIANCE)
            .with_shadows(false);
        let _ = doc.spawn("Sun").component("DirectionalLight", &sun).build();
        let material = Material {
            roughness: self.roughness,
            metallic: 0.0,
            texture_mapping: TextureMapping::Box,
            uv_scale: Vec2::splat(self.repeats()),
            ..Material::from_rgb(0.0, 0.0, 0.0)
        };
        let material = if roughness_texture {
            let scale = self.roughness * 255.0 / f32::from(self.stored_roughness());
            let material = Material {
                roughness: scale,
                ..material
            };
            material.with_metallic_roughness_texture(ROUGHNESS)
        } else {
            material
        };
        // The front of the cube is at z = 0, and larger than the view.
        let side = 2.0 * VIEW;
        let _ = doc
            .spawn("Panel")
            .position_vec(Vec3::new(0.0, 0.0, -0.5 * side))
            .scale(side, side, side)
            .component("Mesh", &Mesh::primitive(PrimitiveType::Cube))
            .material(material.with_normal_texture(PICTURE))
            .build();
        doc
    }
}

/// How far the camera has moved in a frame, in pixels.
pub fn moved(step: u32) -> Vec2 {
    Vec2::new(1.0, 0.37).normalize() * step as f32 / STEPS as f32
}

/// The place of the camera, moved along the panel by this many pixels.
pub fn eye(pixels: Vec2) -> Vec3 {
    let distance = 0.5 * VIEW / (0.5 * FOV_DEGREES.to_radians()).tan();
    (pixels * VIEW / SIZE as f32).extend(distance)
}

/// The light before tone mapping, averaged in each pixel.
fn light(
    renderer: &mut HeadlessRenderer,
    scale: u32,
    pixels: Vec2,
) -> Result<Rgba32FImage, String> {
    renderer.move_camera(eye(pixels), Quat::IDENTITY);
    let light = still::average(&renderer.render_hdr(1)?, scale);
    Ok(Rgba32FImage::from_fn(SIZE, SIZE, |x, y| {
        let [r, g, b] = light.pixels[(y * SIZE + x) as usize];
        image::Rgba([r, g, b, 1.0])
    }))
}

/// The bytes of a PNG file.
fn png(image: image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|err| err.to_string())?;
    Ok(png.into_inner())
}

fn empty() -> Rgba32FImage {
    Rgba32FImage::new(SIZE, SIZE)
}

fn add(sum: &mut Rgba32FImage, part: &Rgba32FImage) {
    for (sum, part) in sum.pixels_mut().zip(part.pixels()) {
        *sum = image::Rgba(std::array::from_fn(|i| sum.0[i] + part.0[i]));
    }
}
