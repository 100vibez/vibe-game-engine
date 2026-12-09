//! The scenes with many materials, and the textures that they need.
//!
//! The textures are generated from the number of their material, so every run gets the same
//! files. They are written to `target/benchmark/materials` when they are missing or differ.

use std::path::Path;

use image::codecs::png::PngEncoder;
use image::{ImageEncoder, RgbaImage};
use vibe_engine::math::Vec4;
use vibe_engine::renderer::Material;

use crate::scenes::{self, Scene};

/// Where the generated textures are written.
const FOLDER: &str = "target/benchmark/materials";
/// Width and height of each texture. Small, because the scene shows how many textures and
/// materials there are, not how large they are.
const SIZE: u32 = 128;

/// The field of 2,500 objects, with `count` materials that each have their own three textures:
/// colour, normals, and roughness with metalness. Neighbours have different materials.
pub fn scene(name: &'static str, count: u32) -> Result<Scene, String> {
    let materials = (0..count)
        .map(material)
        .collect::<Result<Vec<_>, String>>()?;
    let pick = |i: u32| materials[(i % count) as usize].clone();
    Ok(scenes::field(name, 2_500, pick))
}

/// The material with a number, after its textures are written.
fn material(number: u32) -> Result<Material, String> {
    let path = |kind: &str| format!("{FOLDER}/{number:04}-{kind}.png");
    let (color, normal, surface) = (path("color"), path("normal"), path("surface"));
    write(&color, &color_texture(number))?;
    write(&normal, &normal_texture(number))?;
    write(&surface, &surface_texture(number))?;
    Ok(Material {
        base_color: Vec4::ONE,
        metallic: 1.0,
        roughness: 1.0,
        base_color_texture: Some(color),
        normal_texture: Some(normal),
        metallic_roughness_texture: Some(surface),
        ..Default::default()
    })
}

/// A value between 0 and 1 that differs for each number and step.
fn tone(number: u32, step: f32) -> f32 {
    (number as f32 * step).fract()
}

/// Squares of two colours. Their size and colours follow the number.
fn color_texture(number: u32) -> RgbaImage {
    let square = 4 << (number % 4);
    let first = [
        tone(number, 0.618),
        tone(number, 0.324),
        tone(number, 0.754),
    ];
    let second = first.map(|value| 1.0 - value);
    RgbaImage::from_fn(SIZE, SIZE, |x, y| {
        let colour = if (x / square + y / square).is_multiple_of(2) {
            first
        } else {
            second
        };
        let [r, g, b] = colour.map(|value| (value * 200.0 + 30.0) as u8);
        image::Rgba([r, g, b, 255])
    })
}

/// Round bumps. How many there are follows the number.
fn normal_texture(number: u32) -> RgbaImage {
    let waves = (1 + number % 7) as f32;
    let scale = waves * std::f32::consts::TAU / SIZE as f32;
    RgbaImage::from_fn(SIZE, SIZE, |x, y| {
        let (u, v) = (x as f32 * scale, y as f32 * scale);
        let (dx, dy) = (0.5 * u.cos() * v.sin(), 0.5 * u.sin() * v.cos());
        let length = (dx * dx + dy * dy + 1.0).sqrt();
        let encode = |value: f32| ((value / length * 0.5 + 0.5) * 255.0).round() as u8;
        image::Rgba([encode(-dx), encode(-dy), encode(1.0), 255])
    })
}

/// Stripes of roughness in the green channel, and metal in the blue one for some materials,
/// as glTF stores them.
fn surface_texture(number: u32) -> RgbaImage {
    let metal = if number.is_multiple_of(5) { 255 } else { 0 };
    let rough = tone(number, 0.137);
    RgbaImage::from_fn(SIZE, SIZE, |_, y| {
        let stripe = if (y / 8) % 2 == 0 { 0.6 } else { 1.0 };
        let roughness = ((0.1 + rough * 0.8) * stripe * 255.0) as u8;
        image::Rgba([255, roughness, metal, 255])
    })
}

/// Writes a picture as PNG, unless the file already has exactly these bytes.
fn write(path: &str, picture: &RgbaImage) -> Result<(), String> {
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(
            picture.as_raw(),
            picture.width(),
            picture.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|err| format!("{path}: {err}"))?;
    if std::fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    if let Some(folder) = Path::new(path).parent() {
        std::fs::create_dir_all(folder).map_err(|err| format!("{}: {err}", folder.display()))?;
    }
    std::fs::write(path, bytes).map_err(|err| format!("{path}: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-015, criterion 3: the scenes depend only on the code.
    #[test]
    fn textures_depend_only_on_the_number() {
        assert_eq!(color_texture(17), color_texture(17));
        assert_eq!(normal_texture(17), normal_texture(17));
        assert_ne!(color_texture(17), color_texture(18));
        assert_ne!(normal_texture(17), normal_texture(18));
        assert_ne!(surface_texture(17), surface_texture(18));
    }

    #[test]
    fn normals_point_out_of_the_surface() {
        let picture = normal_texture(3);
        assert!(picture.pixels().all(|pixel| pixel[2] > 128));
    }
}
