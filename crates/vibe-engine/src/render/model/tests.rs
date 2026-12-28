//! Tests of the conversion from file to engine materials.

use std::collections::BTreeSet;

use super::*;
use vibe_assets::ModelTexture;

// REQ-RND-009, criterion 2
#[test]
fn values_of_a_file_are_used_as_they_are() {
    let source = ModelMaterial {
        base_color: [0.1, 0.2, 0.3, 0.4],
        metallic: 0.5,
        roughness: 0.6,
        emissive: [0.7, 0.8, 0.9],
        ..Default::default()
    };
    let (material, _) = to_material(&source, 1.0, |_, _, _| None);
    assert_eq!(material.base_color, Vec4::new(0.1, 0.2, 0.3, 0.4));
    assert_eq!((material.metallic, material.roughness), (0.5, 0.6));
    let emitted = material.emissive * material.emissive_intensity;
    assert_eq!(emitted, Vec3::new(0.7, 0.8, 0.9));
}

// REQ-RND-059, criteria 1 and 2
#[test]
fn the_glow_is_the_colour_times_the_strength_times_the_luminance_of_the_file() {
    let source = ModelMaterial {
        emissive: [1.0, 0.5, 0.25],
        emissive_strength: 100.0,
        ..Default::default()
    };
    let (material, _) = to_material(&source, 683.0, |_, _, _| None);
    assert_eq!(material.emissive, Vec3::new(1.0, 0.5, 0.25));
    let emitted = material.emissive * material.emissive_intensity;
    assert_eq!(emitted, Vec3::new(68_300.0, 34_150.0, 17_075.0));

    let (material, _) = to_material(&ModelMaterial::default(), 683.0, |_, _, _| None);
    assert_eq!(material.emissive * material.emissive_intensity, Vec3::ZERO);
}

// REQ-RND-009, criterion 3
#[test]
fn a_part_without_a_material_uses_the_default_of_gltf() {
    let (material, _) = to_material(&ModelMaterial::default(), 1.0, |_, _, _| None);
    assert_eq!(material.base_color, Vec4::ONE);
    assert_eq!((material.metallic, material.roughness), (1.0, 1.0));
    assert_eq!(material.emissive, Vec3::ZERO);
}

// REQ-RND-010, criteria 3 and 5
#[test]
fn each_image_is_loaded_once_for_each_use() {
    let texture = |image_index| ModelTexture {
        image_index,
        ..Default::default()
    };
    let scene = ModelData {
        nodes: vec![],
        clips: Vec::new(),
        meshes: vec![],
        materials: vec![],
        // Two textures show the same image, and one is not used.
        textures: vec![texture(3), texture(3), texture(5)],
        picture_settings: Default::default(),
        emissive_luminance: 1.0,
    };
    let material = ModelMaterial {
        base_color_texture_index: Some(0),
        emissive_texture_index: Some(1),
        normal_texture_index: Some(1),
        // Not in the file.
        occlusion_texture_index: Some(9),
        ..Default::default()
    };
    let images = used_images(&scene, &[&material, &material]);
    assert_eq!(images.keys().copied().collect::<Vec<_>>(), [3]);
    let uses = BTreeSet::from([TextureContent::Color, TextureContent::Normal]);
    assert_eq!(images[&3].contents, uses);
}
