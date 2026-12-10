//! Models that are drawn with the materials and textures of their file.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::{DirectionalLight, Material, RenderPipelineConfig};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

const RED: [u8; 4] = [230, 20, 20, 255];
const BLUE: [u8; 4] = [20, 20, 230, 255];

/// Points on the left and the right part of a model at the origin.
const LEFT: Vec3 = Vec3::new(-1.0, 0.0, 0.0);
const RIGHT: Vec3 = Vec3::new(1.0, 0.0, 0.0);

/// A model of two squares next to each other that face the camera. The left one
/// uses material 0 and the right one material 1. `content` has the materials,
/// textures and images.
fn two_squares(content: Value) -> (Value, Vec<u8>) {
    let mut floats: Vec<f32> = Vec::new();
    for x in [-2.0, 0.0] {
        floats.extend([x, -1.0, 0.0, x + 2.0, -1.0, 0.0]);
        floats.extend([x + 2.0, 1.0, 0.0, x, 1.0, 0.0]);
    }
    floats.extend([0.0, 0.0, 1.0].repeat(4));
    floats.extend([0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
    let mut bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    bytes.extend([0_u16, 1, 2, 0, 2, 3].iter().flat_map(|i| i.to_le_bytes()));

    let view = |offset: usize, length: usize| json!({"buffer": 0, "byteOffset": offset, "byteLength": length});
    let vertices = |view: usize, kind: &str| json!({"bufferView": view, "componentType": 5126, "count": 4, "type": kind});
    let positions = |view: usize, x: f32| {
        let mut accessor = vertices(view, "VEC3");
        accessor["min"] = json!([x, -1.0, 0.0]);
        accessor["max"] = json!([x + 2.0, 1.0, 0.0]);
        accessor
    };
    let primitive = |position: usize, material: usize| json!({"attributes": {"POSITION": position, "NORMAL": 2, "TEXCOORD_0": 3}, "indices": 4, "material": material});
    let mut file = json!({
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [primitive(0, 0), primitive(1, 1)]}],
        "buffers": [{"byteLength": bytes.len()}],
        "bufferViews": [view(0, 48), view(48, 48), view(96, 48), view(144, 32), view(176, 12)],
        "accessors": [
            positions(0, -2.0), positions(1, 0.0), vertices(2, "VEC3"), vertices(3, "VEC2"),
            {"bufferView": 4, "componentType": 5123, "count": 6, "type": "SCALAR"}
        ],
    });
    for (key, value) in content.as_object().expect("content is an object") {
        file[key] = value.clone();
    }
    (file, bytes)
}

fn folder() -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("models");
    std::fs::create_dir_all(&folder).expect("create model folder");
    folder
}

/// Writes a model as `.gltf` with its vertices in a separate file.
pub(crate) fn write_gltf(name: &str, content: Value) -> String {
    let (mut file, bytes) = two_squares(content);
    file["buffers"][0]["uri"] = json!(format!("{name}.bin"));
    std::fs::write(folder().join(format!("{name}.bin")), bytes).expect("write vertices");
    let path = folder().join(format!("{name}.gltf"));
    std::fs::write(&path, file.to_string()).expect("write model");
    path.to_string_lossy().into_owned()
}

/// Writes a model as `.glb` with one image inside.
fn write_glb(name: &str, mut content: Value, image: &[u8]) -> String {
    content["images"] = json!([{"bufferView": 5, "mimeType": "image/png"}]);
    let (mut file, mut bytes) = two_squares(content);
    let view = json!({"buffer": 0, "byteOffset": bytes.len(), "byteLength": image.len()});
    let views = file["bufferViews"].as_array_mut().expect("buffer views");
    views.push(view);
    bytes.extend_from_slice(image);
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    file["buffers"][0]["byteLength"] = json!(bytes.len());
    let mut text = file.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');

    let mut glb = b"glTF".to_vec();
    let total = 12 + 8 + text.len() + 8 + bytes.len();
    for number in [2, total, text.len()] {
        glb.extend((number as u32).to_le_bytes());
    }
    glb.extend(b"JSON");
    glb.extend(text);
    glb.extend((bytes.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(bytes);
    let path = folder().join(format!("{name}.glb"));
    std::fs::write(&path, glb).expect("write model");
    path.to_string_lossy().into_owned()
}

/// Writes an image next to the models and returns its file name.
pub(crate) fn write_image(name: &str, left: [u8; 4], right: [u8; 4]) -> String {
    let image = image::RgbaImage::from_fn(32, 32, |x, _| {
        image::Rgba(if x < 16 { left } else { right })
    });
    let file = format!("{name}.png");
    image.save(folder().join(&file)).expect("save image");
    file
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes
        .chunks(3)
        .flat_map(|chunk| {
            let byte = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
            let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
            (0..4).map(move |i| {
                let digit = DIGITS[(bits >> (18 - 6 * i) & 63) as usize] as char;
                if i <= chunk.len() {
                    digit
                } else {
                    '='
                }
            })
        })
        .collect()
}

/// A scene that looks at the origin, with light from the side of the camera.
pub(crate) fn lit_scene() -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let direction = Vec3::new(-0.3, -0.4, -1.0).normalize();
    scene.sun(DirectionalLight::new(direction, Vec3::ONE).with_intensity(2.0));
    scene
}

fn shoot_model(name: &str, path: &str, material: Option<Material>) -> Option<Shot> {
    let mut scene = lit_scene();
    let mut model = scene.doc.spawn("Model").mesh_asset(path);
    if let Some(material) = material {
        model = model.material(material);
    }
    let _ = model.build();
    scene.shoot(name, &RenderPipelineConfig::default(), 1)
}

/// A dull material in the notation of glTF.
pub(crate) fn dull(color: [f32; 3]) -> Value {
    let [r, g, b] = color;
    json!({"pbrMetallicRoughness": {"baseColorFactor": [r, g, b, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.9}})
}

pub(crate) fn assert_red(color: Vec3) {
    assert!(color.x > color.z + 0.2, "expected red, got {color}");
}

fn assert_blue(color: Vec3) {
    assert!(color.z > color.x + 0.2, "expected blue, got {color}");
}

// REQ-RND-009, criteria 1, 4 and 5
#[test]
fn models_show_the_materials_of_their_file() {
    let materials = json!({"materials": [dull([0.8, 0.02, 0.02]), dull([0.02, 0.02, 0.8])]});
    let path = write_gltf("two_materials", materials);
    let mut scene = lit_scene();
    for (y, material) in [(1.2, None), (-1.2, Some(matte(0.02, 0.8, 0.02)))] {
        let mut model = scene.doc.spawn("Model").position(0.0, y, 0.0);
        model = model.mesh_asset(path.as_str());
        if let Some(material) = material {
            model = model.material(material);
        }
        let _ = model.build();
    }
    let shot = require_gpu!(scene.shoot("model_materials", &RenderPipelineConfig::default(), 1));
    assert_red(shot.color(LEFT + Vec3::Y));
    assert_blue(shot.color(RIGHT + Vec3::Y));
    for part in [LEFT, RIGHT] {
        let color = shot.color(part - Vec3::Y);
        assert!(
            color.y > color.x + 0.2 && color.y > color.z + 0.2,
            "the material of the entity is not used: {color}"
        );
    }
}

/// Checks that a texture of a file changes the picture, and does so exactly as
/// the texture of a `Material` does.
fn assert_same_as_material(
    name: &str,
    material: Value,
    textures: &[(&str, &str)],
    expected: Material,
) {
    let images: Vec<_> = textures
        .iter()
        .map(|(_, uri)| json!({"uri": uri}))
        .collect();
    let sources: Vec<_> = (0..images.len()).map(|i| json!({"source": i})).collect();
    let mut plain = material.clone();
    for (slot, _) in textures {
        *plain.pointer_mut(slot).expect("texture slot") = Value::Null;
    }
    let file = |material: &Value| json!({"materials": [material, material], "textures": sources, "images": images});

    let model = write_gltf(name, file(&material));
    let from_file = require_gpu!(shoot_model(name, &model, None));
    let from_entity = shoot_model(&format!("{name}_expected"), &model, Some(expected));
    let from_entity = from_entity.expect("there is a GPU");
    let difference = from_file.difference(&from_entity);
    assert!(
        difference < 0.0005,
        "{name} differs from a Material: {difference}"
    );

    let model = write_gltf(&format!("{name}_plain"), file(&plain));
    let without = shoot_model(&format!("{name}_plain"), &model, None).expect("there is a GPU");
    let difference = from_file.difference(&without);
    assert!(difference > 0.002, "{name} has no effect: {difference}");
}

pub(crate) fn in_folder(file: &str) -> Option<String> {
    Some(folder().join(file).to_string_lossy().into_owned())
}

// REQ-RND-010, criteria 1 and 4; REQ-RND-009, criterion 2
#[test]
fn textures_of_a_file_look_like_textures_of_a_material() {
    let base = Material {
        base_color: Vec4::new(0.8, 0.7, 0.6, 1.0),
        metallic: 0.7,
        roughness: 0.6,
        ..Default::default()
    };
    let pbr = json!({"baseColorFactor": [0.8, 0.7, 0.6, 1.0], "metallicFactor": 0.7, "roughnessFactor": 0.6});

    let file = write_image("base", RED, BLUE);
    let mut material = json!({"pbrMetallicRoughness": pbr});
    material["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": 0});
    let slot = "/pbrMetallicRoughness/baseColorTexture";
    let expected = Material {
        base_color_texture: in_folder(&file),
        ..base.clone()
    };
    assert_same_as_material("model_base_color", material, &[(slot, &file)], expected);

    let file = write_image("surface", [0, 60, 255, 255], [0, 255, 0, 255]);
    let mut material = json!({"pbrMetallicRoughness": pbr});
    material["pbrMetallicRoughness"]["metallicRoughnessTexture"] = json!({"index": 0});
    let slot = "/pbrMetallicRoughness/metallicRoughnessTexture";
    let expected = Material {
        metallic_roughness_texture: in_folder(&file),
        ..base.clone()
    };
    assert_same_as_material("model_surface", material, &[(slot, &file)], expected);

    let file = write_image("normal", [220, 128, 200, 255], [60, 128, 200, 255]);
    let material =
        json!({"pbrMetallicRoughness": pbr, "normalTexture": {"index": 0, "scale": 0.6}});
    let expected = Material {
        normal_texture: in_folder(&file),
        normal_scale: 0.6,
        ..base.clone()
    };
    assert_same_as_material(
        "model_normal",
        material,
        &[("/normalTexture", &file)],
        expected,
    );

    let file = write_image("occlusion", [0, 0, 0, 255], [128, 0, 0, 255]);
    let material =
        json!({"pbrMetallicRoughness": pbr, "occlusionTexture": {"index": 0, "strength": 0.8}});
    let expected = Material {
        ao_texture: in_folder(&file),
        ao_strength: 0.8,
        ..base.clone()
    };
    assert_same_as_material(
        "model_occlusion",
        material,
        &[("/occlusionTexture", &file)],
        expected,
    );

    let file = write_image("emissive", RED, BLUE);
    let material = json!({"pbrMetallicRoughness": pbr, "emissiveFactor": [0.5, 0.4, 0.3], "emissiveTexture": {"index": 0}});
    let expected = Material {
        emissive: Vec3::new(0.5, 0.4, 0.3),
        emissive_intensity: 1.0,
        emissive_texture: in_folder(&file),
        ..base
    };
    assert_same_as_material(
        "model_emissive",
        material,
        &[("/emissiveTexture", &file)],
        expected,
    );
}

// REQ-RND-010, criterion 3
#[test]
fn one_image_can_hold_colours_and_data() {
    let file = write_image("shared", [90, 120, 150, 255], [200, 160, 40, 255]);
    // A `Material` can only do this with two files.
    let copy = write_image("shared_copy", [90, 120, 150, 255], [200, 160, 40, 255]);
    let material = json!({"pbrMetallicRoughness": {
        "baseColorTexture": {"index": 0}, "metallicRoughnessTexture": {"index": 0}
    }});
    let content = json!({"materials": [material, material], "textures": [{"source": 0}], "images": [{"uri": file}]});
    let model = write_gltf("shared_image", content);
    let from_file = require_gpu!(shoot_model("model_shared", &model, None));
    let expected = Material {
        metallic: 1.0,
        roughness: 1.0,
        base_color_texture: in_folder(&file),
        metallic_roughness_texture: in_folder(&copy),
        ..Material::new(Vec4::ONE)
    };
    let from_entity = shoot_model("model_shared_expected", &model, Some(expected));
    let difference = from_file.difference(&from_entity.expect("there is a GPU"));
    assert!(
        difference < 0.0005,
        "the image is decoded wrongly: {difference}"
    );
}

/// Two dull materials that show texture 0.
fn textured() -> Value {
    let mut material = dull([1.0, 1.0, 1.0]);
    material["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": 0});
    json!({"materials": [material, material], "textures": [{"source": 0}]})
}

// REQ-RND-010, criterion 2
#[test]
fn images_can_be_inside_or_next_to_a_model() {
    // A name with a space is written as %20 in the file.
    let file = write_image("with space", RED, BLUE);
    let png = std::fs::read(folder().join(&file)).expect("read image");

    let mut separate = textured();
    separate["images"] = json!([{"uri": "with%20space.png"}]);
    let mut data_uri = textured();
    data_uri["images"] = json!([{"uri": format!("data:image/png;base64,{}", base64(&png))}]);
    let models = [
        ("image_separate", write_gltf("image_separate", separate)),
        ("image_data_uri", write_gltf("image_data_uri", data_uri)),
        ("image_glb", write_glb("image_glb", textured(), &png)),
    ];
    for (name, path) in models {
        let shot = require_gpu!(shoot_model(name, &path, None));
        // Each square shows the whole image.
        for x in [-2.0, 0.0] {
            assert_red(shot.color(Vec3::new(x + 0.5, 0.0, 0.0)));
            assert_blue(shot.color(Vec3::new(x + 1.5, 0.0, 0.0)));
        }
    }
}

// REQ-RND-010, criterion 5
#[test]
fn a_missing_image_does_not_affect_the_others() {
    let file = write_image("present", BLUE, BLUE);
    let mut left = dull([0.8, 0.02, 0.02]);
    left["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": 0});
    let mut right = dull([1.0, 1.0, 1.0]);
    right["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": 1});
    let content = json!({
        "materials": [left, right],
        "textures": [{"source": 0}, {"source": 1}],
        "images": [{"uri": "missing.png"}, {"uri": file}],
    });
    let path = write_gltf("missing_image", content);
    let shot = require_gpu!(shoot_model("model_missing_image", &path, None));
    // The left square shows its colour without a texture.
    assert_red(shot.color(LEFT));
    assert_blue(shot.color(RIGHT));
}

/// A red model with the given alpha mode in front of a blue wall. The texture is
/// solid on the left and has an alpha of `alpha` on the right.
fn shoot_alpha(name: &str, alpha: u8, factor: f32, mode: Value) -> Option<Shot> {
    let file = write_image(name, [255, 255, 255, 255], [255, 255, 255, alpha]);
    let mut material = textured()["materials"][0].clone();
    material["pbrMetallicRoughness"]["baseColorFactor"] = json!([0.8, 0.02, 0.02, factor]);
    for (key, value) in mode.as_object().expect("alpha mode") {
        material[key] = value.clone();
    }
    let path = write_gltf(
        name,
        json!({"materials": [material, material], "textures": [{"source": 0}], "images": [{"uri": file}]}),
    );
    let mut scene = lit_scene();
    let wall = matte(0.02, 0.02, 0.8);
    scene.cube(Vec3::new(0.0, 0.0, -1.0), Vec3::new(8.0, 8.0, 0.1), wall);
    let _ = scene.doc.spawn("Model").mesh_asset(path).build();
    scene.shoot(name, &RenderPipelineConfig::default(), 1)
}

/// Points on the solid and on the other half of the left square.
const SOLID: Vec3 = Vec3::new(-1.5, 0.0, 0.0);
const THIN: Vec3 = Vec3::new(-0.5, 0.0, 0.0);

// REQ-RND-011, criterion 1
#[test]
fn opaque_parts_of_a_model_ignore_alpha() {
    // The mode is `OPAQUE` when a file does not name one.
    let shot = require_gpu!(shoot_alpha("alpha_opaque", 0, 0.1, json!({})));
    assert_red(shot.color(SOLID));
    assert_red(shot.color(THIN));
}

// REQ-RND-011, criterion 2
#[test]
fn masked_parts_of_a_model_have_holes() {
    let default = json!({"alphaMode": "MASK"});
    let shot = require_gpu!(shoot_alpha("alpha_mask_hole", 115, 1.0, default.clone()));
    assert_red(shot.color(SOLID));
    assert_blue(shot.color(THIN));
    let shot = shoot_alpha("alpha_mask_solid", 140, 1.0, default).expect("there is a GPU");
    assert_red(shot.color(THIN));
    let high = json!({"alphaMode": "MASK", "alphaCutoff": 0.8});
    let shot = shoot_alpha("alpha_mask_cutoff", 140, 1.0, high).expect("there is a GPU");
    assert_blue(shot.color(THIN));
}

// REQ-RND-011, criterion 3
#[test]
fn blended_parts_of_a_model_can_have_alpha_only_in_their_texture() {
    let blend = json!({"alphaMode": "BLEND"});
    let shot = require_gpu!(shoot_alpha("alpha_blend", 128, 1.0, blend));
    assert_red(shot.color(SOLID));
    let (solid, mixed) = (shot.color(SOLID), shot.color(THIN));
    assert!(
        mixed.x < solid.x - 0.1 && mixed.z > solid.z + 0.1,
        "red and blue are not mixed: {mixed}, solid part: {solid}"
    );
}

// REQ-RND-011, criterion 4
#[test]
fn an_opaque_part_is_seen_through_a_blended_one() {
    let mut glass = dull([0.02, 0.8, 0.02]);
    glass["pbrMetallicRoughness"]["baseColorFactor"][3] = json!(0.4);
    glass["alphaMode"] = json!("BLEND");
    let (mut file, bytes) = two_squares(json!({"materials": [dull([0.8, 0.02, 0.02]), glass]}));
    // The glass is a square of its own, in front of the opaque one.
    let primitives = file["meshes"][0]["primitives"].clone();
    file["meshes"] = json!([{"primitives": [primitives[0]]}, {"primitives": [primitives[1]]}]);
    file["nodes"] = json!([{"mesh": 0}, {"mesh": 1, "translation": [-2.0, 0.0, 0.5]}]);
    file["scenes"] = json!([{"nodes": [0, 1]}]);
    file["buffers"][0]["uri"] = json!("glass.bin");
    std::fs::write(folder().join("glass.bin"), bytes).expect("write vertices");
    let path = folder().join("glass.gltf");
    std::fs::write(&path, file.to_string()).expect("write model");

    let shot = require_gpu!(shoot_model("model_glass", &path.to_string_lossy(), None));
    let color = shot.color(LEFT);
    assert!(
        color.x > color.z + 0.15 && color.y > color.z + 0.15,
        "red is not seen through green glass: {color}"
    );
}

// REQ-RND-012
#[test]
fn double_sided_materials_are_visible_and_lit_from_both_sides() {
    let mut double = dull([0.8, 0.8, 0.8]);
    double["doubleSided"] = json!(true);
    let path = write_gltf(
        "sides",
        json!({"materials": [double, dull([0.8, 0.8, 0.8])]}),
    );
    // The light comes from behind the squares, where the camera is, too.
    let shoot = |name: &str, side: f32, effects: bool| {
        let mut config = RenderPipelineConfig::default();
        (config.features.ssao, config.features.ssr) = (effects, effects);
        let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 6.0 * side), Vec3::ZERO);
        let light = DirectionalLight::new(Vec3::new(0.0, 0.0, -side), Vec3::ONE);
        scene.sun(light.with_intensity(3.0));
        let _ = scene.doc.spawn("Model").mesh_asset(path.as_str()).build();
        scene.shoot(name, &config, 1)
    };
    let front = require_gpu!(shoot("sides_front", 1.0, false));
    let back = require_gpu!(shoot("sides_back", -1.0, false));
    for other in [
        &back,
        &require_gpu!(shoot("sides_front_effects", 1.0, true)),
        &require_gpu!(shoot("sides_back_effects", -1.0, true)),
    ] {
        let difference = (front.luma(LEFT) - other.luma(LEFT)).abs();
        assert!(difference < 0.03, "the sides differ by {difference}");
    }
    let sky = back.color_at(WIDTH / 2, 5);
    let hidden = (back.color(RIGHT) - front.color(RIGHT)).length();
    assert!(
        hidden > 0.05,
        "a single-sided back is visible; the sky is {sky}"
    );
}
