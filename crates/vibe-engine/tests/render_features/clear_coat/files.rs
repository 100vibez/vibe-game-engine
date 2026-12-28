//! Clear coats of models, as their files give them.

use serde_json::{json, Value};

use super::*;
use crate::models::{write_gltf, write_image};

/// A black metal under a coat, in the notation of glTF: two squares of it.
fn black(name: &str, change: impl Fn(&mut Value)) -> String {
    let mut material = json!({
        "pbrMetallicRoughness": {
            "baseColorFactor": [0, 0, 0, 1], "metallicFactor": 1, "roughnessFactor": 1
        },
        "extensions": {"KHR_materials_clearcoat": {
            "clearcoatFactor": 1.0, "clearcoatRoughnessFactor": 1.0
        }}
    });
    change(&mut material);
    let extensions = json!(["KHR_materials_clearcoat", "KHR_texture_transform"]);
    write_gltf(
        name,
        json!({
            "extensionsUsed": extensions, "materials": [material, material],
            "textures": [{"source": 0}, {"source": 1}],
            "images": [{"uri": format!("{name}_coat.png")}, {"uri": format!("{name}_occlusion.png")}]
        }),
    )
}

/// The light of the left and of the right part of a model under an even sky of 1.
fn parts(path: &str) -> Option<[f32; 2]> {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    scene.doc.spawn("Model").mesh_asset(path).build();
    let light = light(&scene, &RenderConfig::default(), 1.0)?;
    let part = |x| at(&light, scene.pixel(Vec3::new(x, 0.0, 0.0), SIZE.0, SIZE.1)).x;
    Some([part(-1.0), part(1.0)])
}

/// Criterion 2: the coat of a file is drawn, red of its picture says how much of it there is,
/// and the picture leaves the occlusion as it was.
#[test]
fn req_rnd_152_the_coat_of_a_file_is_drawn_with_its_picture() {
    const HALF: [u8; 4] = [128, 40, 0, 255];
    let written = ["coat_plain", "coat_half", "coat_occluded"].map(|name| {
        write_image(&format!("{name}_coat"), HALF, HALF);
        write_image(&format!("{name}_occlusion"), HALF, HALF);
        black(name, |material| {
            let coat = &mut material["extensions"]["KHR_materials_clearcoat"];
            if name != "coat_plain" {
                coat["clearcoatTexture"] = json!({"index": 0});
                coat["clearcoatRoughnessTexture"] = json!({"index": 0});
            }
            if name == "coat_occluded" {
                material["occlusionTexture"] = json!({"index": 1});
            }
        })
    });
    let [plain, half, occluded] = written.map(|path| parts(&path));
    let (plain, half) = (require_gpu!(plain), half.expect("there is a GPU"));
    let occluded = occluded.expect("there is a GPU");
    // A rough coat mirrors a little less than a smooth one, and the picture makes it smoother.
    assert!(plain[0] > 0.01 && plain[0] < 0.045, "the coat: {plain:?}");
    let full = 0.04;
    assert!((half[0] / full - 0.5).abs() < 0.05, "half of it: {half:?}");
    assert!((half[1] - half[0]).abs() < 1e-3, "{half:?}");
    assert!((occluded[0] / half[0] - 0.5).abs() < 0.02, "{occluded:?}");
}

/// Criterion 2: a model whose occlusion picture cannot be read is drawn, with the picture of its
/// coat.
#[test]
fn req_rnd_152_a_coat_does_not_wait_for_a_lost_occlusion() {
    const HALF: [u8; 4] = [128, 40, 0, 255];
    let [kept, lost] = ["coat_alone", "coat_lost"].map(|name| {
        write_image(&format!("{name}_coat"), HALF, HALF);
        black(name, |material| {
            let coat = &mut material["extensions"]["KHR_materials_clearcoat"];
            coat["clearcoatTexture"] = json!({"index": 0});
            coat["clearcoatRoughnessTexture"] = json!({"index": 0});
            if name == "coat_lost" {
                material["occlusionTexture"] = json!({"index": 1});
            }
        })
    });
    let kept = require_gpu!(parts(&kept));
    let lost = parts(&lost).expect("there is a GPU");
    assert!(kept[0] > 0.015, "{kept:?}");
    assert!((lost[0] - kept[0]).abs() < 1e-4, "{lost:?} for {kept:?}");
}

/// Criterion 2: the picture of a coat is read where its file puts it, by the shader of solid
/// surfaces and by that of blended ones, and it is left out where the occlusion lies otherwise.
#[test]
fn req_rnd_152_the_picture_of_a_coat_is_read_where_the_file_puts_it() {
    // A full rough coat in the left half of the picture, and none in the right half.
    let [full, none] = [[255, 255, 0, 255], [0, 255, 0, 255]];
    // A small piece of one half, over the whole of a square.
    let piece = |texture: u32, left: f32| {
        json!({"index": texture, "extensions": {"KHR_texture_transform":
            {"offset": [left, 0.4], "scale": [0.2, 0.2]}}})
    };
    let drawn = |name: &str, left: f32, occlusion: Option<Value>, alpha_mode: &str| {
        write_image(&format!("{name}_coat"), full, none);
        write_image(&format!("{name}_occlusion"), [255; 4], [255; 4]);
        let path = black(name, |material| {
            let coat = &mut material["extensions"]["KHR_materials_clearcoat"];
            coat["clearcoatTexture"] = piece(0, left);
            coat["clearcoatRoughnessTexture"] = piece(0, left);
            // The base colour has the first coordinate of the mesh, and the coat the second.
            material["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": 1});
            material["alphaMode"] = json!(alpha_mode);
            if let Some(occlusion) = &occlusion {
                material["occlusionTexture"] = occlusion.clone();
            }
        });
        parts(&path)
    };
    for mode in ["OPAQUE", "BLEND"] {
        let name = |what: &str| format!("coat_{what}_{mode}");
        let covered = require_gpu!(drawn(&name("left"), 0.15, None, mode));
        let bare = drawn(&name("right"), 0.65, None, mode).expect("a GPU");
        let beside = drawn(&name("beside"), 0.65, Some(piece(1, 0.65)), mode).expect("a GPU");
        let apart = drawn(&name("apart"), 0.65, Some(json!({"index": 1})), mode).expect("a GPU");
        assert!(covered[0] > 0.01, "{mode}: {covered:?}");
        assert!(bare[0] < 0.05 * covered[0], "{mode}: {bare:?}");
        assert!(beside[0] < 0.05 * covered[0], "{mode}: {beside:?}");
        // Without its picture the coat is all there.
        let same = (apart[0] / covered[0] - 1.0).abs() < 0.02;
        assert!(same, "{mode}: {apart:?} for {covered:?}");
    }
}
