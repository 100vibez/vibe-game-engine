//! REQ-ASSET-031: a highlight on a gentle surface has no steps when the normal map of the
//! surface has 16 bits for each channel.

use std::collections::HashMap;
use std::io::{self, Cursor};
use std::path::Path;

use vibe_engine::assets::{AssetReader, AssetTypeId, NormalBits, VMeta};
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::{FineNormals, HeadlessRenderer, TextureCompression, TextureSettings};
use vibe_engine::renderer::{DirectionalLight, Material, RenderConfig};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::*;
use crate::gpu_driver;

const WATER: &str = "water_normal.png";
/// The steepest slope of the map: that of the water of issue #1308.
const SLOPE: f32 = 0.0128;
/// How far the camera is. From there, all of the surface is seen from one direction.
const FAR: f32 = 400.0;

/// A normal map whose slope goes evenly from `-SLOPE` at its left edge to `SLOPE` at its right
/// edge, as a PNG file with 16 bits for each channel.
fn map() -> Vec<u8> {
    let picture = image::ImageBuffer::from_fn(256, 256, |x, _| {
        let slope = SLOPE * (2.0 * x as f32 / 255.0 - 1.0);
        let direction = Vec3::new(-slope, 0.0, 1.0).normalize();
        image::Rgb(
            direction
                .to_array()
                .map(|part| ((part + 1.0) * 32767.5).round() as u16),
        )
    });
    let mut bytes = Cursor::new(Vec::new());
    let format = image::ImageFormat::Png;
    picture.write_to(&mut bytes, format).expect("encode image");
    bytes.into_inner()
}

/// The `.vmeta` file of a picture whose normal map gets 8 bits.
fn eight_bits() -> Vec<u8> {
    let mut vmeta = VMeta::generate("file", AssetTypeId::Texture2D);
    vmeta.import.normal_bits = Some(NormalBits::Eight);
    vmeta
        .to_json()
        .expect("the metadata is written")
        .into_bytes()
}

fn reader(files: &[(&str, Vec<u8>)]) -> AssetReader {
    let files: HashMap<String, Vec<u8>> = files
        .iter()
        .map(|(name, bytes)| ((*name).to_owned(), bytes.clone()))
        .collect();
    AssetReader::new(move |file: &Path| {
        let found = file.to_str().and_then(|name| files.get(name));
        found.cloned().ok_or_else(|| io::ErrorKind::NotFound.into())
    })
}

/// A shiny square with the map, seen from far away through a narrow lens, with the light
/// behind the camera: where the surface is level it mirrors the light into the lens, and the
/// highlight fades towards both edges with the slope.
fn water(name: &str, files: &[(&str, Vec<u8>)], fine_normals: FineNormals) -> Option<Shot> {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, FAR), Vec3::ZERO);
    scene.doc = SceneDocument::new("gentle water");
    scene
        .doc
        .spawn("Camera")
        .position_vec(scene.eye)
        .looking_at(scene.target)
        .camera_perspective(0.6)
        .build();
    scene.sun(DirectionalLight::new(Vec3::NEG_Z, Vec3::ONE).with_intensity(LIGHT));
    let shiny = Material {
        base_color: Vec4::ONE,
        metallic: 1.0,
        roughness: 0.07,
        ..Default::default()
    };
    scene.cube(
        Vec3::ZERO,
        Vec3::splat(2.0),
        shiny.with_normal_texture(WATER),
    );
    let textures = TextureSettings {
        compression: TextureCompression::default(),
        folder: None,
        fine_normals,
    };
    let (doc, config) = (
        scene.doc.clone(),
        scene.with_light(&RenderConfig::default()),
    );
    let open = || HeadlessRenderer::with_textures(doc, config, &textures, WIDTH, HEIGHT);
    let mut renderer = gpu_driver::open(open)?;
    renderer.world_mut().insert_resource(reader(files));
    Some(scene.shoot_with(&mut renderer, name, 2))
}

/// The brightness of the light. The highlight is bright but not white.
const LIGHT: f32 = 0.0001;

/// The brightness of each column of the square, from 0 to 255: the mean of the rows around
/// the middle of the picture.
fn columns(shot: &Shot) -> Vec<f32> {
    let rows = HEIGHT / 2 - 40..HEIGHT / 2 + 40;
    let column = |x: u32| {
        let sum: f32 = rows
            .clone()
            .map(|y| {
                let [r, g, b, _] = shot.image.get_pixel(x, y).0;
                luma(Vec3::new(f32::from(r), f32::from(g), f32::from(b)))
            })
            .sum();
        sum / rows.len() as f32
    };
    (WIDTH / 2 - 58..WIDTH / 2 + 58).map(column).collect()
}

/// The largest step between two neighbouring columns, as a part of the whole range of the
/// highlight, and the range.
fn largest_step(columns: &[f32]) -> (f32, f32) {
    let (low, high) = columns
        .iter()
        .fold((f32::MAX, f32::MIN), |(low, high), value| {
            (low.min(*value), high.max(*value))
        });
    let steps = columns.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    (steps.fold(0.0, f32::max) / (high - low), high - low)
}

/// Criteria 6 and 7. The numbers are parts of the range of the highlight. On an even ramp of
/// 116 columns the steepest part of the highlight changes by about 4 % of it from one column
/// to the next; a map with 8 bits has two or three directions in all, so the highlight is a
/// few flat bands with jumps of more than half the range between them.
#[test]
fn req_asset_031_a_highlight_on_a_gentle_surface_has_no_steps() {
    let fine = [(WATER, map())];
    let coarse = [(WATER, map()), ("water_normal.png.vmeta", eight_bits())];
    let best = require_gpu!(water("normal_bits_16", &fine, FineNormals::Best));
    let floats = require_gpu!(water("normal_bits_floats", &fine, FineNormals::Floats));
    let eight = require_gpu!(water("normal_bits_8", &coarse, FineNormals::Best));
    let step = |name: &str, shot: &Shot| {
        let (step, range) = largest_step(&columns(shot));
        println!(
            "{name}: largest step {:.1} % of the range of {range:.1}",
            step * 100.0
        );
        assert!(range > 10.0, "{name}: the highlight has a range of {range}");
        (step, range)
    };
    let ((of_best, range), (of_floats, _)) = (step("best", &best), step("floats", &floats));
    let (of_eight, coarse_range) = step("8 bits", &eight);

    // With 8 bits no pixel has the direction that mirrors the light into the lens, so the
    // top of the highlight is missing too.
    assert!(of_eight >= 0.5, "8 bits: {of_eight}");
    assert!(coarse_range < 0.6 * range, "{coarse_range} of {range}");
    assert!(of_floats <= 0.22, "floats: {of_floats}");
    assert!(of_best <= of_floats, "{of_best} > {of_floats}");
    // A device that has whole numbers of 16 bits shows another picture with them than with
    // floats, and a smoother one. Which devices have them is the test of `Fine::of`.
    if best.image != floats.image {
        assert!(of_best <= 0.08, "16 bits: {of_best}");
    }
}
