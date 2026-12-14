//! REQ-RND-041: settings beside a picture say how its textures are made and read.

use std::collections::HashMap;
use std::io::{self, Cursor};
use std::path::Path;

use serde_json::{json, Value};
use vibe_engine::assets::{build_asset_pack, AssetReader, AssetRoot, AssetTypeId, VMeta};
use vibe_engine::assets::{ImportSettings, PictureCompression, TextureEdges, TextureFilter};
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::TextureCompression;
use vibe_engine::renderer::{Material, RenderConfig, Surface, Tonemapping};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::models::{lit_scene, two_squares};

const ART: &str = "art.png";
const ART_SETTINGS: &str = "art.png.vmeta";
const MODEL: &str = "squares.gltf";

pub type File = (&'static str, Vec<u8>);

fn png(side: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let image = image::RgbaImage::from_fn(side, side, |x, y| image::Rgba(pixel(x, y)));
    let mut bytes = Cursor::new(Vec::new());
    let format = image::ImageFormat::Png;
    image.write_to(&mut bytes, format).expect("encode image");
    bytes.into_inner()
}

/// Squares of one pixel in two colours.
fn board(side: u32, colors: [[u8; 4]; 2]) -> Vec<u8> {
    png(side, |x, y| colors[((x + y) % 2) as usize])
}

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

/// A `.vmeta` file with these settings.
pub fn vmeta(import: ImportSettings) -> Vec<u8> {
    let mut vmeta = VMeta::generate("file", AssetTypeId::Texture2D);
    vmeta.import = import;
    vmeta.to_json().expect("the metadata is written").into()
}

pub fn nearest() -> ImportSettings {
    ImportSettings {
        filter: Some(TextureFilter::Nearest),
        ..Default::default()
    }
}

fn clamped() -> ImportSettings {
    ImportSettings {
        edges: Some(TextureEdges::Clamp),
        ..Default::default()
    }
}

pub fn reader(files: &[File]) -> AssetReader {
    let files: HashMap<_, _> = files.iter().cloned().collect();
    AssetReader::new(move |file: &Path| {
        let found = file.to_str().and_then(|name| files.get(name));
        found.cloned().ok_or_else(|| io::ErrorKind::NotFound.into())
    })
}

/// Two squares side by side that face the camera. Their texture coordinates go from `from` to
/// `to`, and `content` has their materials and pictures.
fn squares([from, to]: [f32; 2], content: Value) -> [File; 2] {
    let (mut file, mut bytes) = two_squares(content);
    // The last floats before the indices are the texture coordinates, from 0 to 1.
    for place in bytes[144..176].as_chunks_mut::<4>().0 {
        *place = (from + (to - from) * f32::from_le_bytes(*place)).to_le_bytes();
    }
    file["buffers"][0]["uri"] = json!("squares.bin");
    [(MODEL, file.to_string().into()), ("squares.bin", bytes)]
}

/// The files of two squares that each show the whole picture.
fn whole() -> [File; 2] {
    squares([0.0, 1.0], json!({"materials": [{}, {}]}))
}

/// Colours as they are lit, without a curve over them.
fn plain(surface: Surface) -> RenderConfig {
    RenderConfig {
        surface,
        tonemapping: Tonemapping::None,
        ..Default::default()
    }
}

/// Draws the two squares, with `material` in place of those of the file if there is one.
fn shoot(
    name: &str,
    config: &RenderConfig,
    material: Option<Material>,
    compression: TextureCompression,
    reader: AssetReader,
) -> Option<Shot> {
    let mut scene = lit_scene();
    let mut model = scene.doc.spawn("Model").mesh_asset(MODEL);
    if let Some(material) = material {
        model = model.material(material);
    }
    let _ = model.build();
    let mut renderer = scene.renderer_with(config, compression)?;
    renderer.world_mut().insert_resource(reader);
    let name = format!("texture_settings_{name}");
    Some(scene.shoot_with(&mut renderer, &name, 1))
}

/// A surface that only shines, with the colours of `ART`.
fn shining() -> Material {
    Material {
        emissive: Vec3::ONE,
        emissive_texture: Some(ART.to_owned()),
        ..matte(0.0, 0.0, 0.0)
    }
}

/// Draws the squares with the picture `art`, which has the settings `import` beside it.
fn shine(name: &str, art: &[u8], import: Option<ImportSettings>) -> Option<Shot> {
    let mut files = whole().to_vec();
    files.push((ART, art.to_vec()));
    files.extend(import.map(|import| (ART_SETTINGS, vmeta(import))));
    let config = plain(Surface::Deferred);
    let compression = TextureCompression::default();
    shoot(name, &config, Some(shining()), compression, reader(&files))
}

/// The share of pixels inside the squares whose channel is neither dark nor bright.
fn between(shot: &Shot, channel: usize) -> f32 {
    let (left, top) = shot.pixel(Vec3::new(-1.95, 0.95, 0.0));
    let (right, bottom) = shot.pixel(Vec3::new(1.95, -0.95, 0.0));
    let (mut mixed, mut all) = (0.0, 0.0);
    for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
        let value = shot.image.get_pixel(x, y).0[channel];
        all += 1.0;
        if (60..=200).contains(&value) {
            mixed += 1.0;
        }
    }
    mixed / all
}

/// Criterion 1: a small picture that is enlarged has hard edges with the nearest pixel, and
/// soft ones without the setting.
#[test]
fn req_rnd_041_the_nearest_pixel_gives_hard_edges() {
    let art = board(4, [BLACK, WHITE]);

    let soft = require_gpu!(shine("soft", &art, None));
    let hard = require_gpu!(shine("hard", &art, Some(nearest())));

    let (soft, hard) = (between(&soft, 1), between(&hard, 1));
    assert!(soft > 0.2, "{soft} of the pixels are mixed without it");
    assert_eq!(hard, 0.0, "the share of mixed pixels");
}

/// A picture with another colour in each quarter: red, green above, blue, white below.
fn quarters() -> Vec<u8> {
    png(32, |x, y| match (x < 16, y < 16) {
        (true, true) => [255, 0, 0, 255],
        (false, true) => [0, 255, 0, 255],
        (true, false) => [0, 0, 255, 255],
        (false, false) => WHITE,
    })
}

/// Criteria 2 and 5: outside its edges a picture shows its edge, or the picture again without
/// the setting. The setting beside a model is for the pictures inside its file.
#[test]
fn req_rnd_041_a_picture_ends_at_its_edges_or_repeats() {
    // Each square shows the picture in its middle, and half a picture around it.
    let mut material = json!({"pbrMetallicRoughness": {"baseColorFactor": [0, 0, 0, 1]}});
    material["emissiveFactor"] = json!([1, 1, 1]);
    material["emissiveTexture"] = json!({"index": 0});
    let art = quarters();
    let image = json!({"bufferView": 5, "mimeType": "image/png"});
    let content =
        json!({"materials": [material, material], "textures": [{"source": 0}], "images": [image]});
    let [(name, model), (bin, mut bytes)] = squares([-0.5, 1.5], content);
    let mut model: Value = serde_json::from_slice(&model).expect("JSON");
    let view = json!({"buffer": 0, "byteOffset": bytes.len(), "byteLength": art.len()});
    let views = model["bufferViews"].as_array_mut().expect("buffer views");
    views.push(view);
    bytes.extend(art);
    model["buffers"][0]["byteLength"] = json!(bytes.len());
    let files = vec![(name, model.to_string().into_bytes()), (bin, bytes)];
    let shoot = |name: &str, files: &[File]| {
        let compression = TextureCompression::default();
        let config = plain(Surface::Deferred);
        shoot(name, &config, None, compression, reader(files))
    };

    let repeated = require_gpu!(shoot("repeated", &files));
    let settings = ("squares.gltf.vmeta", vmeta(clamped()));
    let clamped = require_gpu!(shoot("clamped", &[files, vec![settings]].concat()));

    // Near the corners of the left square, which are outside the picture on both sides.
    let corner = |x: f32, y: f32| Vec3::new(-1.0 + 0.85 * x, 0.85 * y, 0.0);
    let (red, green, blue, white) = (Vec3::X, Vec3::Y, Vec3::Z, Vec3::ONE);
    for (x, y, edge, opposite) in [
        (-1.0, 1.0, red, white),
        (1.0, 1.0, green, blue),
        (-1.0, -1.0, blue, green),
        (1.0, -1.0, white, red),
    ] {
        for (shot, expected) in [(&clamped, edge), (&repeated, opposite)] {
            let color = shot.color(corner(x, y));
            assert!(
                color.distance(expected) < 0.15,
                "{color} at {x}, {y} in place of {expected}"
            );
        }
    }
    let middle = corner(0.3, 0.3);
    assert!(clamped.color(middle).distance(repeated.color(middle)) < 0.01);
}

/// Criterion 3: a fine pattern that is drawn smaller is grey with smaller versions, and shows
/// single pixels without them.
///
/// Both read the nearest pixel. A linear filter may take several samples for a pixel of the
/// screen, and how many is up to the driver, so it can give grey without smaller versions.
#[test]
fn req_rnd_041_without_smaller_versions_the_pixels_of_the_picture_are_drawn() {
    let art = board(256, [BLACK, WHITE]);
    let one_size = ImportSettings {
        generate_mips: Some(false),
        ..nearest()
    };

    let smaller = require_gpu!(shine("smaller", &art, Some(nearest())));
    let one_size = require_gpu!(shine("one_size", &art, Some(one_size)));

    let (smaller, one_size) = (between(&smaller, 1), between(&one_size, 1));
    assert!(smaller > 0.99, "{smaller} of the pixels are grey");
    assert_eq!(one_size, 0.0, "the share of grey pixels");
}

/// Criterion 4: a picture that is not compressed is drawn in every byte as in a game that
/// compresses nothing, and not as a compressed one.
#[test]
fn req_rnd_041_without_compression_the_colours_are_those_of_the_picture() {
    // Colours with no order, which blocks cannot hold.
    let art = png(64, |x, y| {
        let mixed = (x * 73 + y * 179 + x * y * 31).wrapping_mul(2_654_435_761);
        let [r, g, b, _] = mixed.to_le_bytes();
        [r, g, b, 255]
    });
    let settings = ImportSettings {
        compression: Some(PictureCompression::None),
        ..Default::default()
    };

    let set = require_gpu!(shine("uncompressed", &art, Some(settings)));
    let compressed = require_gpu!(shine("compressed", &art, None));
    let mut files = whole().to_vec();
    files.push((ART, art));
    let (config, off) = (plain(Surface::Deferred), TextureCompression::Off);
    let exact = shoot("exact", &config, Some(shining()), off, reader(&files));
    let exact = exact.expect("there is a GPU");

    assert!(set.image == exact.image, "the colours are not exact");
    // A GPU that cannot read blocks compresses nothing.
    if compressed.image == exact.image {
        eprintln!("the textures of this GPU are never compressed");
    }
}

/// A material that shows a pattern in one of its textures only.
fn with_texture_in(slot: usize) -> Material {
    let mut material = Material {
        base_color: Vec4::new(0.6, 0.6, 0.6, 1.0),
        metallic: 1.0,
        roughness: 1.0,
        emissive: Vec3::splat(0.2),
        ..Default::default()
    };
    let slots = [
        &mut material.base_color_texture,
        &mut material.metallic_roughness_texture,
        &mut material.normal_texture,
        &mut material.emissive_texture,
        &mut material.ao_texture,
    ];
    *slots.into_iter().nth(slot).expect("five textures") = Some(ART.to_owned());
    material
}

/// Criterion 5: every texture of a material is read with its own settings, for solid objects
/// with deferred and with forward lighting. The other textures of the material have none.
#[test]
fn req_rnd_041_each_texture_of_a_material_has_its_own_sampler() {
    let art = board(4, [[60, 60, 60, 255], [200, 200, 200, 255]]);
    for (surface, way) in [
        (Surface::Deferred, "deferred"),
        (Surface::Forward, "forward"),
    ] {
        for slot in 0..5 {
            let shoot = |kind: &str, extra: &[File]| {
                let mut files = whole().to_vec();
                files.push((ART, art.clone()));
                files.extend_from_slice(extra);
                let name = format!("{way}_{slot}_{kind}");
                let material = Some(with_texture_in(slot));
                let compression = TextureCompression::default();
                shoot(
                    &name,
                    &plain(surface),
                    material,
                    compression,
                    reader(&files),
                )
            };
            let soft = require_gpu!(shoot("soft", &[]));
            let hard = require_gpu!(shoot("hard", &[(ART_SETTINGS, vmeta(nearest()))]));

            let pixels = soft.image.pixels().zip(hard.image.pixels());
            let changed = pixels.filter(|(soft, hard)| soft != hard).count();
            assert!(changed > 2000, "{way}, texture {slot}: {changed} pixels");
        }
    }
}

/// Criterion 5: two textures of one material, one with the nearest pixel and one without.
#[test]
fn req_rnd_041_one_material_can_mix_hard_and_soft_textures() {
    let files = [
        &whole()[..],
        &[
            (ART, board(4, [BLACK, [255, 0, 0, 255]])),
            (ART_SETTINGS, vmeta(nearest())),
            ("soft.png", board(4, [BLACK, [0, 0, 255, 255]])),
        ],
    ]
    .concat();
    let material = Material {
        base_color: Vec4::ONE,
        base_color_texture: Some("soft.png".to_owned()),
        ..shining()
    };
    for (surface, name) in [
        (Surface::Deferred, "mix"),
        (Surface::Forward, "mix_forward"),
    ] {
        let compression = TextureCompression::default();
        let material = Some(material.clone());
        let shot = shoot(name, &plain(surface), material, compression, reader(&files));
        let shot = require_gpu!(shot);

        assert_eq!(between(&shot, 0), 0.0, "{name}: red is hard");
        assert!(between(&shot, 2) > 0.2, "{name}: blue is soft");
    }
}

/// Criterion 7: settings with an unknown value do not keep a picture from being drawn. None of
/// them is used.
#[test]
fn req_rnd_041_a_picture_with_an_unknown_value_is_drawn_without_settings() {
    let art = board(4, [BLACK, WHITE]);
    let valid = String::from_utf8(vmeta(nearest())).expect("JSON");
    let wrong = valid.replace("\"filter\"", "\"edges\": \"round\", \"filter\"");
    let mut files = whole().to_vec();
    files.extend([(ART, art.clone()), (ART_SETTINGS, wrong.into_bytes())]);

    let none = require_gpu!(shine("none", &art, None));
    let (config, compression) = (plain(Surface::Deferred), TextureCompression::default());
    let shot = shoot(
        "wrong",
        &config,
        Some(shining()),
        compression,
        reader(&files),
    );

    assert!(require_gpu!(shot).image == none.image);
}

/// Criterion 8: a game that reads its assets from a pack draws what it draws from the folder.
#[test]
fn req_rnd_041_a_pack_gives_the_same_picture() {
    let pixel_art = ImportSettings {
        generate_mips: Some(false),
        compression: Some(PictureCompression::None),
        edges: Some(TextureEdges::Clamp),
        ..nearest()
    };
    let art = board(4, [BLACK, WHITE]);
    let mut files = whole().to_vec();
    files.extend([(ART, art.clone()), (ART_SETTINGS, vmeta(pixel_art.clone()))]);
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let (root, names) = (AssetRoot::default(), [MODEL, "squares.bin", ART]);
    build_asset_pack(&root, &reader(&files), &names, &mut pack, &mut index)
        .expect("the pack is built");
    let packed = AssetReader::of_pack_bytes(pack.into_inner(), &index, &root);
    let packed = packed.expect("the pack opens");

    let loose = require_gpu!(shine("loose", &art, Some(pixel_art)));
    let (config, compression) = (plain(Surface::Deferred), TextureCompression::default());
    let from_pack = shoot("packed", &config, Some(shining()), compression, packed);

    assert!(require_gpu!(from_pack).image == loose.image);
    assert_eq!(between(&loose, 1), 0.0);
}
