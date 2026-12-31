//! Where the textures of a file lie on its meshes: their sets of texture coordinates and
//! their transforms (REQ-ASSET-044).

use std::f32::consts::FRAC_PI_2;

use super::load;
use crate::model::{TexturePlacement, TextureSlot};
use crate::GltfLoader;

/// The texture of a slot with the transform `transform`, as JSON.
fn transformed(transform: &str) -> String {
    format!(r#"{{"index":0,"extensions":{{"KHR_texture_transform":{transform}}}}}"#)
}

/// Where the textures of the first material of the test below lie.
fn placements_of_the_file() -> [(TextureSlot, TexturePlacement); 5] {
    let plain = TexturePlacement::default();
    [
        (
            TextureSlot::BaseColor,
            TexturePlacement {
                scale: [30.0, 20.0],
                ..plain
            },
        ),
        (
            TextureSlot::MetallicRoughness,
            TexturePlacement {
                coordinates: 1,
                ..plain
            },
        ),
        (
            TextureSlot::Normal,
            TexturePlacement {
                coordinates: 0,
                offset: [0.25, 0.5],
                rotation: 1.5,
                scale: [2.0, 4.0],
            },
        ),
        (
            TextureSlot::Occlusion,
            TexturePlacement {
                coordinates: 1,
                offset: [0.0, 1.5],
                ..plain
            },
        ),
        // The transform names the set of coordinates in place of that of the texture.
        (
            TextureSlot::Emissive,
            TexturePlacement {
                coordinates: 1,
                rotation: 0.5,
                ..plain
            },
        ),
    ]
}

// REQ-ASSET-044, criterion 1
#[test]
fn req_asset_044_the_transform_and_the_coordinates_of_each_texture_are_read() {
    let materials = format!(
        r#""extensionsUsed":["KHR_texture_transform","KHR_materials_transmission"],
        "extensionsRequired":["KHR_texture_transform"],
        "materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{base},
            "metallicRoughnessTexture":{{"index":0,"texCoord":1}}}},
            "normalTexture":{normal},"occlusionTexture":{occlusion},"emissiveTexture":{emissive}}},
            {{"emissiveTexture":{{"index":0}}}},
            {{"extensions":{{"KHR_materials_transmission":{{"transmissionTexture":{glass}}}}}}}],
        "textures":[{{"source":0}}],"images":[{{"uri":"my%20image.png"}}]"#,
        glass = transformed(r#"{"offset":[0.5,0],"scale":[1,3]}"#),
        base = transformed(r#"{"scale":[30,20]}"#),
        normal = transformed(r#"{"offset":[0.25,0.5],"rotation":1.5,"scale":[2,4]}"#),
        occlusion = transformed(r#"{"offset":[0,1.5]}"#)
            .replace(r#""index":0"#, r#""index":0,"texCoord":1"#),
        emissive = transformed(r#"{"texCoord":1,"rotation":0.5}"#),
    );
    let scene = load(&materials);
    let material = &scene.materials[0];
    let plain = TexturePlacement::default();
    for (slot, placement) in placements_of_the_file() {
        assert_eq!(material.texture_index(slot), Some(0), "{slot:?}");
        assert_eq!(material.placement(slot), placement, "{slot:?}");
    }
    // A texture without a transform lies as the mesh has its first coordinates.
    assert_eq!(scene.materials[1].placement(TextureSlot::Emissive), plain);
    let glass = TexturePlacement {
        offset: [0.5, 0.0],
        scale: [1.0, 3.0],
        ..plain
    };
    assert_eq!(scene.materials[2].transmission_texture_index, Some(0));
    assert_eq!(
        scene.materials[2].placement(TextureSlot::Transmission),
        glass
    );
}

// REQ-ASSET-044, criterion 2: the direction of the turn and the order of the three steps.
#[test]
fn req_asset_044_a_coordinate_is_scaled_then_turned_then_moved() {
    let placement = TexturePlacement {
        coordinates: 0,
        offset: [0.5, 0.25],
        rotation: FRAC_PI_2,
        scale: [2.0, 3.0],
    };
    // (1, 1) is scaled to (2, 3). A quarter turn takes (u, v) to (v, -u): (3, -2).
    let [u, v] = placement.applied([1.0, 1.0]);
    assert!((u - 3.5).abs() < 1e-5 && (v + 1.75).abs() < 1e-5, "{u} {v}");
    let moved = TexturePlacement {
        rotation: 0.0,
        ..placement
    };
    assert_eq!(moved.applied([1.0, 1.0]), [2.5, 3.25]);
    assert_eq!(
        TexturePlacement::default().applied([0.3, -7.0]),
        [0.3, -7.0]
    );
}

// REQ-ASSET-044, criteria 3 and 8
#[test]
fn req_asset_044_the_second_coordinates_of_a_mesh_are_read() {
    let folder = tempfile::tempdir().expect("create folder");
    let positions = [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let first = [[0.0_f32, 0.0], [1.0, 0.0], [0.0, 1.0]];
    let second = [[0.5_f32, 0.5], [0.75, 0.5], [0.5, 0.25]];
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(
        positions
            .as_flattened()
            .iter()
            .flat_map(|v| v.to_le_bytes()),
    );
    for set in [first, second] {
        bytes.extend(set.as_flattened().iter().flat_map(|v| v.to_le_bytes()));
    }
    std::fs::write(folder.path().join("mesh.bin"), &bytes).expect("write buffer");
    let json = r#"{"asset":{"version":"2.0"},
        "buffers":[{"uri":"mesh.bin","byteLength":84}],
        "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},
            {"buffer":0,"byteOffset":36,"byteLength":24},{"buffer":0,"byteOffset":60,"byteLength":24}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"},
            {"bufferView":2,"componentType":5126,"count":3,"type":"VEC2"}],
        "extensionsUsed":["KHR_texture_transform"],
        "images":[{"uri":"data:image/png;base64,AQID"}],"textures":[{"source":0}],
        "materials":[{"occlusionTexture":{"index":0,"texCoord":1}},
            {"occlusionTexture":{"index":0,"extensions":{"KHR_texture_transform":{"scale":[2,2]}}}}],
        "meshes":[{"primitives":[
            {"attributes":{"POSITION":0,"TEXCOORD_0":1,"TEXCOORD_1":2},"material":0},
            {"attributes":{"POSITION":0,"TEXCOORD_0":1},"material":0},
            {"attributes":{"POSITION":0,"TEXCOORD_0":1,"TEXCOORD_1":2},"material":1},
            {"attributes":{"POSITION":0,"TEXCOORD_0":1,"TEXCOORD_1":2}}]}],
        "nodes":[{"mesh":0}],"scenes":[{"nodes":[0]}],"scene":0}"#;
    let path = folder.path().join("model.gltf");
    std::fs::write(&path, json).expect("write model");
    let reader = crate::AssetReader::default();
    let bytes = std::fs::read(&path).expect("read model");
    let (model, left_out) = GltfLoader::read_for_pack(&reader, &path, &bytes).expect("load model");
    let [both, one, unused, bare] = &model.meshes[0].parts[..] else {
        panic!("four parts");
    };
    assert_eq!(both.uvs.as_deref(), Some(&first[..]));
    assert_eq!(both.second_uvs.as_deref(), Some(&second[..]));
    assert_eq!(one.uvs.as_deref(), Some(&first[..]));
    assert_eq!(one.second_uvs, None);
    // A set that no texture of the part lies on takes no memory.
    assert_eq!((&unused.second_uvs, &bare.second_uvs), (&None, &None));
    // Criterion 8: neither the set nor the transform is among what the model does not carry.
    assert_eq!(left_out, Vec::<String>::new());
}

// REQ-ASSET-044, criterion 6
#[test]
fn req_asset_044_a_texture_on_a_third_set_of_coordinates_is_left_out() {
    let scene = load(
        r#""materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0,"texCoord":2}},
            "normalTexture":{"index":0,"texCoord":1},"occlusionTexture":{"index":0,"texCoord":3},
            "emissiveTexture":{"index":0}}],
        "textures":[{"source":0}],"images":[{"uri":"my%20image.png"}]"#,
    );
    let material = &scene.materials[0];
    assert_eq!(material.base_color_texture_index, None);
    assert_eq!(material.occlusion_texture_index, None);
    assert_eq!(material.normal_texture_index, Some(0));
    assert_eq!(material.placement(TextureSlot::Normal).coordinates, 1);
    assert_eq!(material.emissive_texture_index, Some(0));
}

/// A material with a texture in each of these slots, which lies as given.
fn textured(slots: &[(TextureSlot, TexturePlacement)]) -> crate::ModelMaterial {
    use TextureSlot::{
        BaseColor, ClearCoat, Emissive, MetallicRoughness, Normal, Occlusion, Transmission,
    };
    let mut material = crate::ModelMaterial::default();
    for (slot, placement) in slots {
        let index = match slot {
            BaseColor => &mut material.base_color_texture_index,
            MetallicRoughness => &mut material.metallic_roughness_texture_index,
            Normal => &mut material.normal_texture_index,
            Occlusion => &mut material.occlusion_texture_index,
            Emissive => &mut material.emissive_texture_index,
            Transmission => &mut material.transmission_texture_index,
            ClearCoat => &mut material.clearcoat_texture_index,
            TextureSlot::DiffuseTransmission => {
                &mut material.diffuse_transmission_color_texture_index
            }
        };
        *index = Some(0);
        material.placements[*slot as usize] = *placement;
    }
    material
}

const PLAIN: TexturePlacement = TexturePlacement {
    coordinates: 0,
    offset: [0.0, 0.0],
    rotation: 0.0,
    scale: [1.0, 1.0],
};
const REPEATED: TexturePlacement = TexturePlacement {
    scale: [30.0, 30.0],
    ..PLAIN
};
const ON_SECOND: TexturePlacement = TexturePlacement {
    coordinates: 1,
    ..PLAIN
};

// REQ-ASSET-044, criterion 4
#[test]
fn req_asset_044_a_mesh_carries_two_coordinates_for_the_textures_of_its_material() {
    use TextureSlot::{BaseColor, Normal, Occlusion};
    // Nothing lies otherwise than the base colour: one coordinate.
    let one = textured(&[(BaseColor, REPEATED), (Normal, REPEATED)]).coordinate_streams();
    assert_eq!((one.first, one.second), (REPEATED, None));
    assert!(one.on_second.is_empty() && one.left_out.is_empty());

    // Without a base colour texture the first coordinate is that of the first texture.
    let paint = textured(&[(Normal, REPEATED), (Occlusion, ON_SECOND)]);
    let two = paint.coordinate_streams();
    assert_eq!((two.first, two.second), (REPEATED, Some(ON_SECOND)));
    assert_eq!(two.on_second, [Occlusion]);
    assert!(two.left_out.is_empty());
    assert_eq!(paint.applied_texture(Occlusion), Some(0));
}

// REQ-ASSET-044, criterion 5
#[test]
fn req_asset_044_a_texture_that_lies_in_a_third_way_is_left_out() {
    use TextureSlot::{BaseColor, Emissive, MetallicRoughness, Normal, Occlusion, Transmission};
    // A third placement is left out; a texture after it that fits one of the two is not.
    let many = textured(&[
        (BaseColor, PLAIN),
        (MetallicRoughness, REPEATED),
        (Normal, REPEATED),
        (Occlusion, ON_SECOND),
        (Emissive, PLAIN),
    ]);
    let three = many.coordinate_streams();
    assert_eq!((three.first, three.second), (PLAIN, Some(REPEATED)));
    assert_eq!(three.on_second, [MetallicRoughness, Normal]);
    assert_eq!(three.left_out, [Occlusion]);
    assert_eq!(many.applied_texture(Occlusion), None);
    assert_eq!(many.applied_texture(Emissive), Some(0));

    // The transmission map is in one picture with the emissive map, so it lies as that does.
    let glass = textured(&[(Emissive, PLAIN), (Transmission, ON_SECOND)]);
    let apart = glass.coordinate_streams();
    assert_eq!((apart.second, apart.left_out), (None, vec![Transmission]));
    let alone = textured(&[(BaseColor, PLAIN), (Transmission, ON_SECOND)]).coordinate_streams();
    assert_eq!(alone.on_second, [Transmission]);

    // A slot without a texture does not count, whatever its placement says.
    let mut unused = textured(&[(BaseColor, PLAIN)]);
    unused.placements[Normal as usize] = REPEATED;
    assert_eq!(unused.coordinate_streams().second, None);
}

// REQ-RND-152, criterion 2: the picture of the coat is in one picture with the occlusion map,
// so it lies as that does.
#[test]
fn req_rnd_152_the_picture_of_a_coat_lies_as_the_occlusion_does() {
    use TextureSlot::{BaseColor, ClearCoat, Emissive, Occlusion, Transmission};
    let apart = textured(&[(Occlusion, PLAIN), (ClearCoat, ON_SECOND)]);
    let streams = apart.coordinate_streams();
    assert_eq!((streams.second, streams.left_out), (None, vec![ClearCoat]));
    assert_eq!(apart.applied_texture(ClearCoat), None);
    assert_eq!(apart.applied_texture(Occlusion), Some(0));

    let together = textured(&[
        (BaseColor, PLAIN),
        (Occlusion, REPEATED),
        (ClearCoat, REPEATED),
    ]);
    let streams = together.coordinate_streams();
    assert_eq!(streams.on_second, [Occlusion, ClearCoat]);
    assert!(streams.left_out.is_empty());

    let alone = textured(&[(BaseColor, PLAIN), (ClearCoat, ON_SECOND)]);
    assert_eq!(alone.coordinate_streams().on_second, [ClearCoat]);
    assert!(alone.reads_second_set());

    // Each pair for itself: glass that lies apart does not take the coat with it.
    let both = textured(&[
        (Occlusion, PLAIN),
        (Emissive, PLAIN),
        (Transmission, REPEATED),
        (ClearCoat, PLAIN),
    ]);
    assert_eq!(both.coordinate_streams().left_out, [Transmission]);

    // What lies apart from its partner takes no coordinate from the others, and no memory.
    let free = textured(&[
        (BaseColor, PLAIN),
        (Emissive, PLAIN),
        (Transmission, REPEATED),
        (ClearCoat, ON_SECOND),
    ]);
    let streams = free.coordinate_streams();
    assert_eq!(streams.on_second, [ClearCoat]);
    assert_eq!(streams.left_out, [Transmission]);
    assert!(free.reads_second_set() && !apart.reads_second_set());
}

// REQ-RND-167, criterion 3
#[test]
fn req_rnd_167_a_placement_can_be_undone() {
    let placement = TexturePlacement {
        coordinates: 1,
        offset: [0.3, -2.0],
        rotation: 0.9,
        scale: [0.25, -0.1],
    };
    let ([a, b, c, d], start) = placement.undone().expect("it has a way back");
    for metres in [[0.0, 0.0], [130.0, 3.5], [-2.0, 7.0]] {
        let [u, v] = placement.applied(metres);
        let back = [a * u + c * v + start[0], b * u + d * v + start[1]];
        for (back, metres) in back.iter().zip(metres) {
            assert!((back - metres).abs() < 1e-3, "{back} for {metres}");
        }
    }
    let flat = TexturePlacement {
        scale: [0.0, 1.0],
        ..placement
    };
    assert_eq!(flat.undone(), None);
}
