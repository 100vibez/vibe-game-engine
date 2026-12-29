//! Tests of the conversion from file to engine materials.

use std::collections::BTreeSet;

use super::*;
use vibe_assets::{ModelTexture, TextureSlot};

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
        level_sizes: Vec::new(),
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

/// A material whose normal map repeats 30 times, with these other textures.
fn with_repeated_normals(others: ModelMaterial) -> ModelMaterial {
    let mut material = ModelMaterial {
        normal_texture_index: Some(2),
        ..others
    };
    material.placements[TextureSlot::Normal as usize].scale = [30.0, 30.0];
    material
}

// REQ-ASSET-044, criterion 5
#[test]
fn req_asset_044_a_texture_that_lies_in_a_third_way_is_not_in_the_material() {
    let mut source = with_repeated_normals(ModelMaterial {
        base_color_texture_index: Some(0),
        occlusion_texture_index: Some(1),
        emissive_texture_index: Some(3),
        ..Default::default()
    });
    source.placements[TextureSlot::Occlusion as usize].coordinates = 1;
    let id = TextureId::File(AssetId::new(1));
    let named = |index: usize, _, _| Some((format!("texture {index}"), id));
    let (material, ids) = to_material(&source, 1.0, named);
    assert_eq!(material.base_color_texture.as_deref(), Some("texture 0"));
    assert_eq!(material.normal_texture.as_deref(), Some("texture 2"));
    assert_eq!(material.emissive_texture.as_deref(), Some("texture 3"));
    assert_eq!(material.ao_texture, None);
    assert_eq!(ids.map(|id| id.is_some()), [true, false, true, true, false]);
}

// REQ-ASSET-044, criterion 7
#[test]
fn req_asset_044_the_roughness_takes_the_spread_of_a_normal_map_only_where_both_lie_alike() {
    let alike = ModelMaterial {
        metallic_roughness_texture_index: Some(1),
        normal_texture_index: Some(2),
        ..Default::default()
    };
    let apart = with_repeated_normals(alike.clone());
    for (source, with_normals) in [(&alike, Some(2)), (&apart, None)] {
        let asked = std::cell::Cell::new(None);
        let texture = |index: usize, content, normals| {
            if content == TextureContent::MetallicRoughness {
                asked.set(Some((index, normals)));
            }
            None
        };
        to_material(source, 1.0, texture);
        assert_eq!(asked.get(), Some((1, with_normals)));
        let pairs = spread_pairs(&[source]);
        assert_eq!(pairs.len(), usize::from(with_normals.is_some()));
    }
}

// REQ-RND-154, criterion 8
#[test]
fn req_rnd_154_the_colour_of_a_cutout_is_a_texture_of_its_own() {
    let texture = |image_index| ModelTexture {
        image_index,
        ..Default::default()
    };
    let scene = ModelData {
        nodes: vec![],
        clips: Vec::new(),
        meshes: vec![],
        materials: vec![],
        textures: vec![texture(3), texture(4)],
        picture_settings: Default::default(),
        emissive_luminance: 1.0,
        level_sizes: Vec::new(),
    };
    let cut = ModelMaterial {
        base_color_texture_index: Some(0),
        emissive_texture_index: Some(1),
        alpha_mode: vibe_assets::AlphaMode::Mask { cutoff: 0.5 },
        ..Default::default()
    };
    assert_eq!(cutout::cut_texture(&cut), Some((0, 0.5)));
    // The shaders multiply the alpha of the texture by that of the colour factor, so the
    // texture is made for the cutoff over the factor.
    let fainter = |alpha| ModelMaterial {
        base_color: [1.0, 1.0, 1.0, alpha],
        ..cut.clone()
    };
    assert_eq!(cutout::cut_texture(&fainter(0.625)), Some((0, 0.8)));
    assert_eq!(
        cutout::cut_texture(&fainter(0.4)),
        None,
        "nothing reaches it"
    );
    assert_eq!(cutout::cut_texture(&fainter(0.0)), None);
    // The plain texture of its colour is not made: the material shows the one that is made
    // for its cutoff.
    let images = used_images(&scene, &[&cut]);
    assert_eq!(images.keys().copied().collect::<Vec<_>>(), [4]);

    // A material that blends the same picture shows it as before.
    let blended = ModelMaterial {
        alpha_mode: vibe_assets::AlphaMode::Blend,
        ..cut.clone()
    };
    assert_eq!(cutout::cut_texture(&blended), None);
    let images = used_images(&scene, &[&cut, &blended]);
    assert_eq!(images.keys().copied().collect::<Vec<_>>(), [3, 4]);
    assert!(images[&3].contents.contains(&TextureContent::Color));
}
