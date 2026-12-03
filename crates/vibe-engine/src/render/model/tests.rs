//! Tests of the conversion from file to engine materials.

use super::*;
use vibe_assets::gltf_loader::GltfTexture;

// REQ-RND-009, criterion 2
#[test]
fn values_of_a_file_are_used_as_they_are() {
    let source = GltfMaterial {
        base_color: [0.1, 0.2, 0.3, 0.4],
        metallic: 0.5,
        roughness: 0.6,
        emissive: [0.7, 0.8, 0.9],
        ..Default::default()
    };
    let material = to_material(&source, |_, _| None);
    assert_eq!(material.base_color, Vec4::new(0.1, 0.2, 0.3, 0.4));
    assert_eq!((material.metallic, material.roughness), (0.5, 0.6));
    let emitted = material.emissive * material.emissive_intensity;
    assert_eq!(emitted, Vec3::new(0.7, 0.8, 0.9));
}

// REQ-RND-009, criterion 3
#[test]
fn a_part_without_a_material_uses_the_default_of_gltf() {
    let material = to_material(&GltfMaterial::default(), |_, _| None);
    assert_eq!(material.base_color, Vec4::ONE);
    assert_eq!((material.metallic, material.roughness), (1.0, 1.0));
    assert_eq!(material.emissive, Vec3::ZERO);
}

// REQ-RND-010, criteria 3 and 5
#[test]
fn each_image_is_loaded_once_for_colours_and_once_for_data() {
    let texture = |image_index| GltfTexture {
        image_index,
        ..Default::default()
    };
    let scene = GltfScene {
        nodes: vec![],
        meshes: vec![],
        materials: vec![],
        // Two textures show the same image, and one is not used.
        textures: vec![texture(3), texture(3), texture(5)],
    };
    let material = GltfMaterial {
        base_color_texture_index: Some(0),
        emissive_texture_index: Some(1),
        normal_texture_index: Some(1),
        // Not in the file.
        occlusion_texture_index: Some(9),
        ..Default::default()
    };
    let images = used_images(&scene, &[&material, &material]);
    assert_eq!(images.keys().copied().collect::<Vec<_>>(), [3]);
    assert_eq!(images[&3].is_srgb, BTreeSet::from([false, true]));
    assert_ne!(texture_name("a", 3, true), texture_name("a", 3, false));
}

#[test]
fn the_centre_of_a_part_is_the_centre_of_its_box() {
    let vertex = |x: f32| vibe_renderer::vertex::Vertex {
        position: [x, 1.0, 0.0],
        normal: [0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
    };
    let mesh = MeshData {
        vertices: vec![vertex(2.0), vertex(2.5), vertex(6.0)],
        indices: vec![0, 1, 2],
    };
    assert_eq!(center(&mesh), Vec3::new(4.0, 1.0, 0.0));
}
