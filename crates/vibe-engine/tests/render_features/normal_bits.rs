//! REQ-ASSET-031: a highlight on a gentle surface has no steps when the normal map of the
//! surface has 16 bits for each channel.

use std::collections::HashMap;
use std::io::{self, Cursor};
use std::path::Path;

use vibe_engine::assets::{AssetNames, AssetReader, AssetTypeId, Assets, EncodedImage};
use vibe_engine::assets::{NormalBits, VMeta};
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

/// The direction of the map at a column: the slope goes evenly from `-SLOPE` at the left edge
/// to `SLOPE` at the right edge.
fn direction(x: u32) -> [f32; 3] {
    let slope = SLOPE * (2.0 * x as f32 / 255.0 - 1.0);
    Vec3::new(-slope, 0.0, 1.0).normalize().to_array()
}

/// A picture as a PNG file.
fn png<P>(picture: &image::ImageBuffer<P, Vec<P::Subpixel>>) -> Vec<u8>
where
    P: image::PixelWithColorType,
    [P::Subpixel]: image::EncodableLayout,
{
    let mut bytes = Cursor::new(Vec::new());
    let format = image::ImageFormat::Png;
    picture.write_to(&mut bytes, format).expect("encode image");
    bytes.into_inner()
}

/// The normal map as a PNG file with 16 bits for each channel.
fn map() -> Vec<u8> {
    let number = |part: f32| ((part + 1.0) * 32767.5).round() as u16;
    png(&image::ImageBuffer::from_fn(256, 256, |x, _| {
        image::Rgb(direction(x).map(number))
    }))
}

/// The same map as a PNG file with 8 bits for each channel.
fn map_of_8_bits() -> Vec<u8> {
    let number = |part: f32| ((part + 1.0) * 127.5).round() as u8;
    png(&image::ImageBuffer::from_fn(256, 256, |x, _| {
        image::Rgb(direction(x).map(number))
    }))
}

/// The `.vmeta` file of a picture whose normal map gets 8 bits.
fn eight_bits() -> Vec<u8> {
    let mut vmeta = VMeta::generate(AssetTypeId::Texture2D);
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

/// The roughness of the square of criteria 6 and 7.
const SHINY: f32 = 0.07;
/// A roughness near that of a mirror: the highlight is a third as wide.
const MIRROR: f32 = 0.03;

/// A shiny square with the map, seen from far away through a narrow lens, with the light
/// behind the camera: where the surface is level it mirrors the light into the lens, and the
/// highlight fades towards both edges with the slope.
fn water(name: &str, files: &[(&str, Vec<u8>)], fine_normals: FineNormals) -> Option<Shot> {
    let (scene, mut renderer) = square(files, fine_normals, SHINY)?;
    Some(scene.shoot_with(&mut renderer, name, 2))
}

/// The scene of the square with a roughness, and a renderer for it that reads `files`.
fn square(
    files: &[(&str, Vec<u8>)],
    fine_normals: FineNormals,
    roughness: f32,
) -> Option<(TestScene, HeadlessRenderer)> {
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
        roughness,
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
    Some((scene, renderer))
}

/// Puts another file under the handle of the map, as a game that changes its store does.
fn put(renderer: &mut HeadlessRenderer, file: Vec<u8>) {
    let world = renderer.world_mut();
    let names = world.resource::<AssetNames>();
    let map = names
        .find::<EncodedImage>(WATER)
        .expect("the map has a name");
    let mut pictures = world.resource_mut::<Assets<EncodedImage>>();
    let kept = pictures.get_mut(&map).expect("the map is loaded");
    *kept = EncodedImage::new(file).expect("a picture");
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

/// Criteria 6, 7 and 8. The numbers are parts of the range of the highlight. On an even ramp of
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
    // Floats that hold the direction with a sign are as smooth here as whole numbers of 16
    // bits. Floats that held it from 0 to 1 had steps of 14 to 17 % of the range.
    assert!(of_floats <= 0.08, "floats: {of_floats}");
    assert!(of_best <= 0.08, "the best form of the device: {of_best}");
}

/// Criterion 8. On a surface near a mirror the highlight is a third as wide, so a step of the
/// directions is a larger part of it: floats that held the direction from 0 to 1 showed steps
/// there of 26 % of the range on the software driver and 31 % on an RTX 2080 SUPER.
#[test]
fn req_asset_031_floats_show_no_bands_on_a_mirror() {
    let fine = [(WATER, map())];
    let mut steps = [0.0; 2];
    for (step, form) in steps
        .iter_mut()
        .zip([FineNormals::Floats, FineNormals::Best])
    {
        let (scene, mut renderer) = require_gpu!(square(&fine, form, MIRROR));
        let shot = scene.shoot_with(&mut renderer, &format!("normal_mirror_{form:?}"), 2);
        let (largest, range) = largest_step(&columns(&shot));
        println!(
            "{form:?}: largest step {:.1} % of the range of {range:.1}",
            largest * 100.0
        );
        assert!(
            range > 10.0,
            "{form:?}: the highlight has a range of {range}"
        );
        *step = largest;
    }
    let [of_floats, of_best] = steps;
    assert!(of_floats <= MIRROR_STEP, "floats: {of_floats}");
    assert!(
        of_best <= MIRROR_STEP,
        "the best form of the device: {of_best}"
    );
}

/// The largest step of the highlight on the mirror, as a part of its range. The highlight
/// itself is steep there: whole numbers of 16 bits give 6.8 to 6.9 %.
const MIRROR_STEP: f32 = 0.1;

/// Criterion 8. The shader reads a map as the texture that is bound holds it. A map that a
/// game replaces changes its form with its file: floats with a sign from a file of 16 bits,
/// numbers from 0 to 1 from a file of 8 bits.
#[test]
fn req_asset_031_a_map_that_changes_its_form_is_read_in_its_new_form() {
    let (fine, coarse) = ([(WATER, map())], [(WATER, map_of_8_bits())]);
    let floats = FineNormals::Floats;
    let of_16 = require_gpu!(water("normal_sign_16", &fine, floats));
    let of_8 = require_gpu!(water("normal_sign_8", &coarse, floats));
    let apart = of_16.difference(&of_8);
    assert!(
        apart > 0.001,
        "the two files give the same picture: {apart}"
    );

    let (scene, mut renderer) = require_gpu!(square(&fine, floats, SHINY));
    let first = scene.shoot_with(&mut renderer, "normal_sign_first", 2);
    put(&mut renderer, map_of_8_bits());
    let then = scene.shoot_with(&mut renderer, "normal_sign_then_8", 4);
    put(&mut renderer, map());
    let back = scene.shoot_with(&mut renderer, "normal_sign_back_16", 4);
    for (name, shot, same) in [
        ("first", &first, &of_16),
        ("with 8 bits", &then, &of_8),
        ("with 16 bits again", &back, &of_16),
    ] {
        let off = shot.difference(same);
        println!("{name}: {off} from its own picture, the two are {apart} apart");
        assert!(off < apart * 0.05, "{name}: {off} of {apart}");
    }
}
