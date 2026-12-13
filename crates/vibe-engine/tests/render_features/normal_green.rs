//! REQ-RND-038: a setting beside a file says that green points down in its normal maps.

use std::collections::HashMap;
use std::io::{self, Cursor};
use std::path::Path;

use serde_json::{json, Value};
use vibe_engine::assets::{build_asset_pack, AssetReader, AssetRoot, AssetTypeId, NormalGreen};
use vibe_engine::assets::{vmeta_path_for, VMeta};
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{DirectionalLight, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::models::{write_file, write_glb, write_gltf};

const WALL: &str = "wall_normal.png";
/// Green above its middle value, and the same amount below it.
const GREEN: u8 = 220;
const OPPOSITE: u8 = 255 - GREEN;

/// A normal map of one direction. With `GREEN` it is tilted towards the top of the picture
/// when green points up, and towards the bottom when green points down.
fn map(green: u8) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(32, 32, image::Rgba([128, green, 215, 255]));
    let mut bytes = Cursor::new(Vec::new());
    let format = image::ImageFormat::Png;
    image.write_to(&mut bytes, format).expect("encode image");
    bytes.into_inner()
}

/// The `.vmeta` file of a file in which green points down.
fn down() -> Vec<u8> {
    let mut vmeta = VMeta::generate("file", AssetTypeId::Texture2D);
    vmeta.import.normal_green = Some(NormalGreen::Down);
    let json = vmeta.to_json().expect("the metadata is written");
    json.into_bytes()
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

/// A scene that looks at the origin. The light comes from above, so a surface that is tilted
/// up is brighter.
fn scene_under_light() -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let light = DirectionalLight::new(Vec3::new(0.0, -1.0, -1.0).normalize(), Vec3::ONE);
    scene.sun(light.with_intensity(2.0));
    scene
}

/// A cube with the normal map `WALL`, which `reader` reads.
fn wall(name: &str, config: &RenderConfig, reader: AssetReader) -> Option<Shot> {
    let mut scene = scene_under_light();
    let material = matte(0.5, 0.5, 0.5).with_normal_texture(WALL);
    scene.cube(Vec3::ZERO, Vec3::splat(2.0), material);
    let mut renderer = scene.renderer(config)?;
    renderer.world_mut().insert_resource(reader);
    Some(scene.shoot_with(&mut renderer, name, 2))
}

/// The brightness of the middle of the side of the cube that faces the camera.
fn side(shot: &Shot) -> f32 {
    shot.luma(Vec3::new(0.0, 0.0, 1.0))
}

/// Criteria 2 and 3: the setting of a picture turns its relief around, exactly as if the
/// picture had the opposite green. Without it, green points up. With effects that read the
/// directions of the surfaces from a texture, the result is the same.
#[test]
fn req_rnd_038_the_setting_of_a_picture_turns_its_relief_around() {
    for (kind, config) in [
        ("plain", RenderConfig::default()),
        ("effects", screen_effects(true)),
    ] {
        let shoot = |name: &str, files: &[(&str, Vec<u8>)]| {
            wall(&format!("green_{kind}_{name}"), &config, reader(files))
        };
        let settings = "wall_normal.png.vmeta";
        let up = require_gpu!(shoot("up", &[(WALL, map(GREEN))]));
        let set_down = require_gpu!(shoot("down", &[(WALL, map(GREEN)), (settings, down())]));
        let opposite = require_gpu!(shoot("opposite", &[(WALL, map(OPPOSITE))]));

        let (bright, dark) = (side(&up), side(&set_down));
        assert!(bright > dark + 0.1, "{kind}: up {bright}, down {dark}");
        assert_eq!(set_down.changed_pixels(&opposite), 0, "{kind}");
    }
}

/// Criterion 4: settings that are not valid do not keep the picture from being drawn. It is
/// drawn as one without settings.
#[test]
fn req_rnd_038_a_picture_with_settings_that_are_not_valid_is_drawn() {
    let plain = [(WALL, map(GREEN))];
    let plain = require_gpu!(wall(
        "green_no_settings",
        &RenderConfig::default(),
        reader(&plain)
    ));
    let files = [
        (WALL, map(GREEN)),
        ("wall_normal.png.vmeta", b"not JSON".to_vec()),
    ];
    let damaged = require_gpu!(wall(
        "green_damaged",
        &RenderConfig::default(),
        reader(&files)
    ));

    assert_eq!(damaged.changed_pixels(&plain), 0);
}

/// Criterion 6: a game that reads its assets from a pack draws what it draws from the folder.
#[test]
fn req_rnd_038_a_pack_gives_the_same_picture() {
    let files = [(WALL, map(GREEN)), ("wall_normal.png.vmeta", down())];
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let root = AssetRoot::default();
    build_asset_pack(&root, &reader(&files), &[WALL], &mut pack, &mut index)
        .expect("the pack is built");
    let packed = AssetReader::of_pack_bytes(pack.into_inner(), &index, &root);
    let packed = packed.expect("the pack opens");
    let config = RenderConfig::default();

    let from_files = require_gpu!(wall("green_from_files", &config, reader(&files)));
    let from_pack = require_gpu!(wall("green_from_pack", &config, packed));

    assert_eq!(from_pack.changed_pixels(&from_files), 0);
}

/// Materials of a model that show the normal map 0.
fn bumpy() -> Value {
    let mut material = crate::models::dull([0.5, 0.5, 0.5]);
    material["normalTexture"] = json!({"index": 0});
    json!({"materials": [material.clone(), material], "textures": [{"source": 0}]})
}

fn model(name: &str, path: &str) -> Option<f32> {
    let mut scene = scene_under_light();
    let _ = scene.doc.spawn("Model").mesh_asset(path).build();
    let shot = scene.shoot(name, &RenderConfig::default(), 1)?;
    Some(shot.luma(Vec3::new(-1.0, 0.0, 0.0)))
}

fn write_settings(model: &str) {
    let file = vmeta_path_for(Path::new(model).file_name().expect("a file"));
    write_file(&file.to_string_lossy(), &down());
}

/// Criterion 1: the setting of a model is for the normal maps inside it.
#[test]
fn req_rnd_038_the_setting_of_a_model_is_for_the_maps_inside_it() {
    let plain = write_glb("green_inside_up", bumpy(), &map(GREEN));
    let turned = write_glb("green_inside_down", bumpy(), &map(GREEN));
    write_settings(&turned);

    let bright = require_gpu!(model("green_inside_up", &plain));
    let dark = require_gpu!(model("green_inside_down", &turned));

    assert!(bright > dark + 0.1, "up {bright}, down {dark}");
}

/// Criteria 1 and 2: a normal map in a file next to the model has the setting of its own
/// file, and that of the model does not count for it.
#[test]
fn req_rnd_038_a_map_next_to_a_model_has_its_own_setting() {
    let write = |name: &str| {
        let image = format!("{name}_map.png");
        write_file(&image, &map(GREEN));
        let mut content = bumpy();
        content["images"] = json!([{"uri": image}]);
        (write_gltf(name, content), image)
    };
    let (of_model, _) = write("green_beside_model");
    write_settings(&of_model);
    let (of_map, image) = write("green_beside_map");
    write_settings(&image);

    let bright = require_gpu!(model("green_beside_model", &of_model));
    let dark = require_gpu!(model("green_beside_map", &of_map));

    assert!(bright > dark + 0.1, "up {bright}, down {dark}");
}
