//! Tests of the GLTF loader.

use super::materials::base64_decode;
use super::*;
use crate::model::{AlphaMode, ModelMaterial, ModelTexture};

#[test]
fn test_gltf_texture_creation() {
    let texture = ModelTexture {
        name: Some("test_texture".to_string()),
        data: vec![0, 1, 2, 3],
        mime_type: Some("image/png".to_string()),
        ..Default::default()
    };

    assert_eq!(texture.name, Some("test_texture".to_string()));
    assert_eq!(texture.data.len(), 4);
    assert_eq!(texture.mime_type, Some("image/png".to_string()));
}

#[test]
fn test_gltf_material_default() {
    let material = ModelMaterial::default();

    assert_eq!(material.base_color, [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(material.metallic, 1.0);
    assert_eq!(material.roughness, 1.0);
    assert_eq!(material.base_color_texture_index, None);
}

#[test]
fn test_gltf_material_creation() {
    let material = ModelMaterial {
        name: Some("metal".to_string()),
        base_color: [0.8, 0.8, 0.8, 1.0],
        metallic: 0.9,
        roughness: 0.1,
        base_color_texture_index: Some(0),
        ..Default::default()
    };

    assert_eq!(material.name, Some("metal".to_string()));
    assert_eq!(material.base_color[0], 0.8);
    assert_eq!(material.metallic, 0.9);
    assert_eq!(material.roughness, 0.1);
    assert_eq!(material.base_color_texture_index, Some(0));
}

#[test]
fn test_gltf_primitive_creation() {
    let primitive = MeshPart {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: Some(vec![[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]]),
        uvs: Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
        indices: Some(vec![0, 1, 2]),
        material_index: Some(0),
    };

    assert_eq!(primitive.positions.len(), 3);
    assert_eq!(primitive.normals.as_ref().unwrap().len(), 3);
    assert_eq!(primitive.uvs.as_ref().unwrap().len(), 3);
    assert_eq!(primitive.indices.as_ref().unwrap().len(), 3);
    assert_eq!(primitive.material_index, Some(0));
}

#[test]
fn test_gltf_mesh_creation() {
    let mesh = MeshInModel {
        name: Some("test_mesh".to_string()),
        parts: vec![MeshPart {
            positions: vec![[0.0, 0.0, 0.0]],
            normals: None,
            uvs: None,
            indices: None,
            material_index: None,
        }],
    };

    assert_eq!(mesh.name, Some("test_mesh".to_string()));
    assert_eq!(mesh.parts.len(), 1);
}

#[test]
fn test_gltf_scene_creation() {
    let scene = Model {
        nodes: vec![],
        clips: vec![],
        meshes: vec![],
        materials: vec![],
        textures: vec![],
        picture_settings: Default::default(),
        emissive_luminance: 1.0,
    };

    assert_eq!(scene.meshes.len(), 0);
    assert_eq!(scene.materials.len(), 0);
    assert_eq!(scene.textures.len(), 0);
}

#[test]
fn test_base64_decode() {
    // "Hello" in base64 is "SGVsbG8="
    let result = base64_decode("SGVsbG8=").unwrap();
    assert_eq!(result, b"Hello");

    // "ABC" in base64 is "QUJD"
    let result = base64_decode("QUJD").unwrap();
    assert_eq!(result, b"ABC");
}

#[test]
fn test_gltf_error_display() {
    let error = ModelError::ParseError("test error".to_string());
    assert_eq!(error.to_string(), "Parse error: test error");

    let error = ModelError::MissingData("positions".to_string());
    assert_eq!(error.to_string(), "Missing data: positions");

    let error = ModelError::UnsupportedFeature("feature".to_string());
    assert_eq!(error.to_string(), "Unsupported feature: feature");
}

/// Tests that the GLTF loader produces valid vertex data (no garbage values).
/// This test is skipped if the test file doesn't exist.
#[test]
fn test_gltf_loader_no_garbage_data() {
    let test_path = "/Users/gpan/Documents/Karts Project/Content/Models/fox_kart.glb";
    if !std::path::Path::new(test_path).exists() {
        println!("Test file not found, skipping");
        return;
    }

    let scene = GltfLoader::load_from_file(test_path).expect("Failed to load GLB file");

    assert!(!scene.meshes.is_empty(), "Should have at least one mesh");

    for mesh in &scene.meshes {
        for primitive in &mesh.parts {
            assert!(
                !primitive.positions.is_empty(),
                "Primitive should have positions"
            );

            // Check that positions are valid (not garbage)
            let mut bad_count = 0;
            for (i, pos) in primitive.positions.iter().enumerate() {
                let is_bad = !pos[0].is_finite()
                    || !pos[1].is_finite()
                    || !pos[2].is_finite()
                    || pos[0].abs() > 100.0
                    || pos[1].abs() > 100.0
                    || pos[2].abs() > 100.0;

                if is_bad {
                    if bad_count < 5 {
                        println!("Bad vertex {i}: {pos:?}");
                    }
                    bad_count += 1;
                }
            }

            assert_eq!(
                bad_count,
                0,
                "Found {} bad vertices out of {}",
                bad_count,
                primitive.positions.len()
            );

            // Verify first few positions look reasonable
            println!("First 5 positions:");
            for i in 0..5.min(primitive.positions.len()) {
                println!("  Position[{}]: {:?}", i, primitive.positions[i]);
            }
        }
    }
}

/// Writes a file with the given materials and textures, and loads it.
fn load(content: &str) -> Model {
    let folder = tempfile::tempdir().expect("create folder");
    let path = folder.path().join("model.gltf");
    let json = format!(r#"{{"asset":{{"version":"2.0"}},{content}}}"#);
    std::fs::write(&path, json).expect("write model");
    let image = image::RgbaImage::from_pixel(2, 3, image::Rgba([1, 2, 3, 4]));
    image
        .save(folder.path().join("my image.png"))
        .expect("write image");
    let mut scene = GltfLoader::load_from_file(&path).expect("load model");
    // Images in separate files are read when they are decoded.
    for texture in &mut scene.textures {
        if let Ok(decoded) = texture.decode() {
            texture.name = Some(format!("{}x{}", decoded.width(), decoded.height()));
        }
    }
    scene
}

// REQ-RND-010, criteria 2 and 4
#[test]
fn all_textures_and_strengths_of_a_material_are_read() {
    let scene = load(
        r#""materials":[{"emissiveFactor":[0.1,0.2,0.3],
            "pbrMetallicRoughness":{"baseColorTexture":{"index":0},"metallicRoughnessTexture":{"index":1}},
            "normalTexture":{"index":2,"scale":0.5},"occlusionTexture":{"index":3,"strength":0.25},
            "emissiveTexture":{"index":4}}],
        "textures":[{"source":0},{"source":0},{"source":0},{"source":0},{"source":0}],
        "images":[{"uri":"my%20image.png"}]"#,
    );
    let material = &scene.materials[0];
    assert_eq!(material.base_color_texture_index, Some(0));
    assert_eq!(material.metallic_roughness_texture_index, Some(1));
    assert_eq!(material.normal_texture_index, Some(2));
    assert_eq!(material.occlusion_texture_index, Some(3));
    assert_eq!(material.emissive_texture_index, Some(4));
    assert_eq!(material.normal_scale, 0.5);
    assert_eq!(material.occlusion_strength, 0.25);
    assert_eq!(material.emissive, [0.1, 0.2, 0.3]);
    assert_eq!(scene.textures[4].name.as_deref(), Some("2x3"));
}

// REQ-RND-010, criterion 5
#[test]
fn an_unreadable_image_keeps_the_places_of_the_others() {
    let scene = load(
        r#""textures":[{"source":0},{"source":1},{"source":2}],
        "images":[{"uri":"missing.png"},{"uri":"data:broken"},{"uri":"my%20image.png"}]"#,
    );
    assert_eq!(scene.textures.len(), 3);
    assert!(scene.textures[0].decode().is_err());
    assert!(scene.textures[1].decode().is_err());
    assert_eq!(scene.textures[2].name.as_deref(), Some("2x3"));
    assert_eq!(scene.textures[2].image_index, 2);
}

// REQ-RND-010, criterion 6
#[test]
fn a_second_set_of_texture_coordinates_is_left_out() {
    let scene = load(
        r#""materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0,"texCoord":1}},
            "normalTexture":{"index":0,"texCoord":1},"occlusionTexture":{"index":0,"texCoord":1},
            "emissiveTexture":{"index":0}}],
        "textures":[{"source":0}],"images":[{"uri":"my%20image.png"}]"#,
    );
    let material = &scene.materials[0];
    assert_eq!(material.base_color_texture_index, None);
    assert_eq!(material.normal_texture_index, None);
    assert_eq!(material.occlusion_texture_index, None);
    assert_eq!(material.emissive_texture_index, Some(0));
}

// REQ-RND-011, criteria 1 to 3
#[test]
fn the_alpha_mode_is_read_with_its_defaults() {
    let scene = load(
        r#""materials":[{},{"alphaMode":"OPAQUE"},{"alphaMode":"MASK"},
            {"alphaMode":"MASK","alphaCutoff":0.25},{"alphaMode":"BLEND"}]"#,
    );
    let modes: Vec<_> = scene.materials.iter().map(|m| m.alpha_mode).collect();
    assert_eq!(
        modes,
        [
            AlphaMode::Opaque,
            AlphaMode::Opaque,
            AlphaMode::Mask { cutoff: 0.5 },
            AlphaMode::Mask { cutoff: 0.25 },
            AlphaMode::Blend,
        ]
    );
}

/// Loads a file written by `generator`, with these materials.
fn load_written_by(generator: Option<&str>, materials: &str) -> Model {
    let folder = tempfile::tempdir().expect("create folder");
    let path = folder.path().join("lamp.gltf");
    let generator = generator.map_or(String::new(), |name| format!(r#","generator":"{name}""#));
    let json = format!(
        r#"{{"asset":{{"version":"2.0"{generator}}},
        "extensionsUsed":["KHR_materials_emissive_strength"],"materials":{materials}}}"#
    );
    std::fs::write(&path, json).expect("write model");
    GltfLoader::load_from_file(&path).expect("load model")
}

// REQ-RND-059, criterion 1
#[test]
fn the_emissive_strength_of_a_material_is_read() {
    let scene = load_written_by(
        None,
        r#"[{"emissiveFactor":[1.0,0.5,0.25],
            "extensions":{"KHR_materials_emissive_strength":{"emissiveStrength":100.0}}},
            {"emissiveFactor":[0.5,0.5,0.5]}]"#,
    );
    let [lamp, plain] = [&scene.materials[0], &scene.materials[1]];
    assert_eq!(lamp.emissive, [1.0, 0.5, 0.25]);
    assert_eq!(lamp.emissive_strength, 100.0);
    assert_eq!(plain.emissive_strength, 1.0);
    assert_eq!(ModelMaterial::default().emissive_strength, 1.0);
}

// REQ-RND-059, criteria 2 and 3
#[test]
fn the_luminance_of_an_emissive_value_depends_on_the_program_that_wrote_the_file() {
    let written_by = |generator| load_written_by(generator, "[]").emissive_luminance;
    assert_eq!(written_by(None), 1.0);
    assert_eq!(written_by(Some("glTF-Transform v4.1.0")), 1.0);
    let blender = written_by(Some("Khronos glTF Blender I/O v4.4.56"));
    assert_eq!(blender, 683.0);
    assert_eq!(blender, BLENDER_EMISSIVE_LUMINANCE);
}

#[test]
fn req_rnd_081_transmission_uses_the_texture_index_and_first_coordinates() {
    let scene = load(
        r#"
        "extensionsUsed":["KHR_materials_transmission"],
        "extensionsRequired":["KHR_materials_transmission"],
        "images":[{"uri":"my%20image.png"},{"uri":"data:image/png;base64,AQID"}],
        "textures":[{"source":1},{"source":0}],
        "materials":[
            {},
            {"extensions":{"KHR_materials_transmission":{}}},
            {"extensions":{"KHR_materials_transmission":{"transmissionFactor":0,"transmissionTexture":{"index":0}}}},
            {"pbrMetallicRoughness":{"baseColorTexture":{"index":1}},
             "extensions":{"KHR_materials_transmission":{"transmissionFactor":0.5,"transmissionTexture":{"index":1}}}},
            {"extensions":{"KHR_materials_transmission":{"transmissionFactor":1,"transmissionTexture":{"index":0,"texCoord":1}}}}
        ]"#,
    );
    let actual: Vec<_> = scene
        .materials
        .iter()
        .map(|m| (m.transmission, m.transmission_texture_index))
        .collect();
    assert_eq!(
        actual,
        [
            (0., None),
            (0., None),
            (0., Some(0)),
            (0.5, Some(1)),
            (1., None)
        ]
    );
    assert_eq!(scene.textures[0].data, [1, 2, 3]);
    assert_eq!(scene.textures[1].name.as_deref(), Some("2x3"));
    assert_eq!(scene.materials[3].base_color_texture_index, Some(1));
}
