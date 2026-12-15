//! REQ-RND-059: the glow of a model file is its emissive colour times its strength, in the
//! luminance of the program that wrote the file.

use std::path::Path;

use serde_json::{json, Value};
use vibe_engine::assets::{vmeta_path_for, AssetTypeId, VMeta};
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{IndirectLight, Material, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

use super::{dull, in_folder, write_file, write_gltf, write_image, LEFT};
use crate::common::*;

/// The emissive colour of the lamps in the files.
const COLOR: [f32; 3] = [0.3, 0.2, 0.1];
/// The strength that the files give it.
const STRENGTH: f32 = 3.0;
/// The exposure at which a luminance of 683 cd/m² reaches 1: 1.2 · 2^EV100 = 683 (ADR-0040).
const EV100_OF_683: f32 = 9.152;

/// A file of two black squares that glow with `COLOR`, written by `generator`, with the
/// strength `strength` when it is given.
fn lamp(name: &str, generator: Option<&str>, strength: Option<f32>) -> String {
    let mut material = dull([0.0, 0.0, 0.0]);
    material["emissiveFactor"] = json!(COLOR);
    if let Some(strength) = strength {
        let extension = json!({"emissiveStrength": strength});
        material["extensions"] = json!({"KHR_materials_emissive_strength": extension});
    }
    let mut asset = json!({"version": "2.0"});
    if let Some(generator) = generator {
        asset["generator"] = json!(generator);
    }
    let used: Value = json!(["KHR_materials_emissive_strength"]);
    let content =
        json!({"asset": asset, "extensionsUsed": used, "materials": [material, material]});
    write_gltf(name, content)
}

/// Draws a model, or the same model with `material`, before a camera with the exposure
/// `ev100`.
fn shoot(name: &str, path: &str, material: Option<Material>, ev100: f32) -> Option<Shot> {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    scene.exposed(ev100);
    let mut model = scene.doc.spawn("Model").mesh_asset(path);
    if let Some(material) = material {
        model = model.material(material);
    }
    let _ = model.build();
    scene.shoot(name, &RenderConfig::default(), 1)
}

/// Checks that a model looks like it does with a `Material` that glows with `intensity`, and
/// returns the brightness of the glow.
fn assert_glows_with(name: &str, path: &str, intensity: f32, ev100: f32) -> Option<f32> {
    let from_file = shoot(name, path, None, ev100)?;
    let expected = glowing(Vec3::from(COLOR), intensity);
    let from_entity = shoot(&format!("{name}_expected"), path, Some(expected), ev100)?;
    let difference = from_file.difference(&from_entity);
    assert!(
        difference < 0.0005,
        "{name} does not glow with {intensity}: {difference}"
    );
    Some(from_file.luma(LEFT))
}

/// Criterion 1: the strength multiplies the emissive colour, and 1 is its default.
#[test]
fn req_rnd_059_the_strength_multiplies_the_emissive_colour() {
    let strong = lamp("glow_strong", None, Some(STRENGTH));
    let bright = require_gpu!(assert_glows_with("glow_strong", &strong, STRENGTH, 0.0));
    let plain = lamp("glow_plain", None, None);
    let dim = assert_glows_with("glow_plain", &plain, 1.0, 0.0).expect("there is a GPU");
    assert!(bright > dim + 0.1, "strength 3: {bright}, without: {dim}");
}

/// Criterion 3: the files of the exporter of Blender are 683 cd/m² for a value of 1. At the
/// exposure at which 683 cd/m² reaches 1, its lamp is bright and the same file in nits dark.
#[test]
fn req_rnd_059_a_file_of_blender_glows_683_times_brighter() {
    let blender = Some("Khronos glTF Blender I/O v4.4.56");
    let path = lamp("glow_blender", blender, Some(STRENGTH));
    let (intensity, ev100) = (STRENGTH * 683.0, EV100_OF_683);
    let bright = require_gpu!(assert_glows_with("glow_blender", &path, intensity, ev100));
    let nits = lamp("glow_nits", None, Some(STRENGTH));
    let dark = assert_glows_with("glow_nits", &nits, STRENGTH, ev100).expect("there is a GPU");
    assert!(bright > 0.5 && dark < 0.05, "Blender {bright}, nits {dark}");
}

/// Criterion 4: the import settings of the file give the luminance of a value of 1.
#[test]
fn req_rnd_059_the_import_settings_give_the_luminance() {
    let blender = Some("Khronos glTF Blender I/O v4.4.56");
    let path = lamp("glow_set", blender, Some(STRENGTH));
    let mut vmeta = VMeta::generate("file", AssetTypeId::Mesh);
    vmeta.import.emissive_luminance = Some(250.0);
    let json = vmeta.to_json().expect("the metadata is written");
    let file = vmeta_path_for(Path::new(&path).file_name().expect("a file"));
    write_file(&file.to_string_lossy(), json.as_bytes());
    let intensity = STRENGTH * 250.0;
    let _ = require_gpu!(assert_glows_with(
        "glow_set",
        &path,
        intensity,
        EV100_OF_683
    ));
}

/// The light under a glowing panel, by indirect light only, after the rays are prepared.
fn light_under_panel(name: &str, texture: Option<String>, intensity: f32) -> Option<f32> {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_intensity(0.0));
    let panel = Material {
        emissive_texture: texture,
        ..glowing(Vec3::ONE, intensity)
    };
    scene.cube(Vec3::Y * 1.5, Vec3::new(3.0, 0.2, 3.0), panel);
    let mut config = RenderConfig::default();
    config.indirect_light = IndirectLight::Probes;
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = scene.renderer(&config)?;
    let place = Vec3::new(0.0, 0.0, 0.5);
    let mut light = 0.0;
    // The textures are loaded and the scene of the rays is prepared in the background.
    for _ in 0..20 {
        light = scene.shoot_with(&mut renderer, name, 4).luma(place);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Some(light)
}

/// Criterion 7: a lamp gives the indirect light of its glowing texels, not of its whole
/// material. A panel whose emissive texture is black lights the floor as one that is off.
#[test]
fn req_rnd_059_only_the_glowing_texels_give_indirect_light() {
    let off = require_gpu!(light_under_panel("panel_off", None, 0.0));
    let lit = light_under_panel("panel_glows", None, 5.0).expect("there is a GPU");
    let black = write_image("no_glow", [0, 0, 0, 255], [0, 0, 0, 255]);
    let dark = light_under_panel("panel_black", in_folder(&black), 5.0).expect("a GPU");
    assert!(
        lit > off + 0.1,
        "the panel does not light the floor: {lit}, off {off}"
    );
    assert!(
        dark < off + 0.02,
        "a black texture lights the floor: {dark}, off {off}"
    );
}
