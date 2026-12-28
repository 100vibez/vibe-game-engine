//! The light that a thin material passes to its far side, as a file gives it with
//! `KHR_materials_diffuse_transmission` (REQ-RND-154).

use super::load;
use crate::model::{ModelMaterial, TexturePlacement, TextureSlot};

const EXTENSION: &str = "KHR_materials_diffuse_transmission";

/// A file with one material that has `thin` in the extension, and `other` beside it.
fn materials(thin: &str, other: &str) -> Vec<ModelMaterial> {
    let file = format!(
        r#""extensionsUsed":["{EXTENSION}","KHR_texture_transform","KHR_materials_transmission"],
        "materials":[{{"extensions":{{"{EXTENSION}":{thin}}}{other}}}],
        "textures":[{{"source":0}},{{"source":0}}],"images":[{{"uri":"my%20image.png"}}]"#
    );
    load(&file).materials
}

// REQ-RND-154, criterion 1
#[test]
fn req_rnd_154_the_factor_the_colour_and_their_texture_are_read() {
    let read = &materials(
        r#"{"diffuseTransmissionFactor":0.4,"diffuseTransmissionColorFactor":[0.2,0.9,0.1],
            "diffuseTransmissionTexture":{"index":1,"texCoord":1},
            "diffuseTransmissionColorTexture":{"index":1,"texCoord":1}}"#,
        r#","emissiveTexture":{"index":0}"#,
    )[0];
    assert_eq!(read.diffuse_transmission, 0.4);
    assert_eq!(read.diffuse_transmission_color, [0.2, 0.9, 0.1]);
    assert_eq!(read.diffuse_transmission_texture_index, Some(1));
    assert_eq!(read.diffuse_transmission_color_texture_index, Some(1));
    let slot = TextureSlot::DiffuseTransmission;
    assert_eq!(read.texture_index(slot), Some(1));
    assert_eq!(read.placement(slot).coordinates, 1);
    assert!(read.reads_second_set());
    // The picture takes the slot of the emissive texture, which a material without an
    // emission does not show.
    assert_eq!(read.emissive_texture_index, None);

    // A file that names the factor alone passes white light, and one without the extension
    // or with a factor of zero passes none.
    let plain = &materials(r#"{"diffuseTransmissionFactor":0.25}"#, "")[0];
    assert_eq!(plain.diffuse_transmission, 0.25);
    assert_eq!(plain.diffuse_transmission_color, [1.0; 3]);
    assert_eq!(plain.texture_index(slot), None);
    let none = &materials(r#"{"diffuseTransmissionColorTexture":{"index":0}}"#, "")[0];
    assert_eq!(none.diffuse_transmission, 0.0);
    assert_eq!(none.texture_index(slot), None);
    assert_eq!(ModelMaterial::default().diffuse_transmission, 0.0);
}

// REQ-RND-154, criterion 1
#[test]
fn req_rnd_154_the_texture_lies_where_the_file_puts_it() {
    let read = &materials(
        r#"{"diffuseTransmissionFactor":1,"diffuseTransmissionColorTexture":{"index":0,
            "extensions":{"KHR_texture_transform":{"offset":[0.5,0],"scale":[2,3]}}}}"#,
        "",
    )[0];
    let placement = TexturePlacement {
        offset: [0.5, 0.0],
        scale: [2.0, 3.0],
        ..Default::default()
    };
    assert_eq!(read.placement(TextureSlot::DiffuseTransmission), placement);
    assert_eq!(read.diffuse_transmission_texture_index, None);
    let streams = read.coordinate_streams();
    assert_eq!(streams.first, placement);
    assert!(streams.left_out.is_empty());
}

// REQ-RND-154, criterion 2
#[test]
fn req_rnd_154_two_textures_that_differ_are_read_as_that_of_the_colour() {
    for factor in [
        r#"{"index":1}"#,
        r#"{"index":0,"texCoord":1}"#,
        r#"{"index":0,"extensions":{"KHR_texture_transform":{"scale":[2,2]}}}"#,
    ] {
        let thin = format!(
            r#"{{"diffuseTransmissionFactor":0.5,"diffuseTransmissionTexture":{factor},
                "diffuseTransmissionColorTexture":{{"index":0}}}}"#
        );
        let read = &materials(&thin, "")[0];
        assert_eq!(read.diffuse_transmission_color_texture_index, Some(0));
        assert_eq!(read.diffuse_transmission_texture_index, None, "{factor}");
        let placement = read.placement(TextureSlot::DiffuseTransmission);
        assert_eq!(placement, TexturePlacement::default());
    }
    // The texture of the factor alone is read.
    let thin = r#"{"diffuseTransmissionFactor":0.5,"diffuseTransmissionTexture":{"index":1}}"#;
    let read = &materials(thin, "")[0];
    assert_eq!(read.diffuse_transmission_texture_index, Some(1));
    assert_eq!(
        read.texture_index(TextureSlot::DiffuseTransmission),
        Some(1)
    );
}

// REQ-RND-154, criterion 2
#[test]
fn req_rnd_154_a_material_that_glows_or_is_glass_passes_no_light_to_its_far_side() {
    let thin = r#"{"diffuseTransmissionFactor":0.5,"diffuseTransmissionColorTexture":{"index":1}}"#;
    let glowing = r#","emissiveFactor":[0,1,0],"emissiveTexture":{"index":0}"#;
    let read = &materials(thin, glowing)[0];
    assert_eq!(read.diffuse_transmission, 0.0);
    assert_eq!(read.texture_index(TextureSlot::DiffuseTransmission), None);
    assert_eq!(read.emissive_texture_index, Some(0), "the emission stays");

    let file = format!(
        r#""extensionsUsed":["{EXTENSION}","KHR_materials_transmission"],
        "materials":[{{"extensions":{{"{EXTENSION}":{thin},
            "KHR_materials_transmission":{{"transmissionFactor":0.9}}}}}}],
        "textures":[{{"source":0}},{{"source":0}}],"images":[{{"uri":"my%20image.png"}}]"#
    );
    let glass = &load(&file).materials[0];
    assert_eq!(glass.transmission, 0.9);
    assert_eq!(glass.diffuse_transmission, 0.0);
}

// REQ-RND-154, criteria 1 and 2
#[test]
fn req_rnd_154_a_thin_material_shows_its_picture_and_none_in_its_place() {
    // A texture that the file does not have is not read.
    let missing = r#"{"diffuseTransmissionFactor":0.4,
        "diffuseTransmissionColorTexture":{"index":7},"diffuseTransmissionTexture":{"index":7}}"#;
    let read = &materials(missing, "")[0];
    assert_eq!(read.diffuse_transmission, 0.4);
    assert_eq!(read.diffuse_transmission_texture_index, None);
    assert_eq!(read.texture_index(TextureSlot::DiffuseTransmission), None);

    // A transmission texture without a factor is in the place of the picture in a
    // renderer: it is not shown, and takes no coordinate of the mesh.
    let file = format!(
        r#""extensionsUsed":["{EXTENSION}","KHR_materials_transmission"],
        "materials":[{{"extensions":{{
            "{EXTENSION}":{{"diffuseTransmissionFactor":0.5,
                "diffuseTransmissionColorTexture":{{"index":1}}}},
            "KHR_materials_transmission":{{"transmissionFactor":0,
                "transmissionTexture":{{"index":0,"texCoord":1}}}}}}}}],
        "textures":[{{"source":0}},{{"source":0}}],"images":[{{"uri":"my%20image.png"}}]"#
    );
    let read = &load(&file).materials[0];
    assert!(read.passes_light());
    assert_eq!(read.texture_index(TextureSlot::Transmission), None);
    assert_eq!(
        read.texture_index(TextureSlot::DiffuseTransmission),
        Some(1)
    );
    let streams = read.coordinate_streams();
    assert_eq!(streams.second, None);
    assert!(streams.left_out.is_empty());
}

// REQ-RND-154, criterion 1
#[test]
fn req_rnd_154_the_extension_is_not_among_what_a_file_leaves_out() {
    let folder = tempfile::tempdir().expect("create folder");
    let path = folder.path().join("model.gltf");
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"extensionsUsed":["{EXTENSION}","KHR_lights_punctual"],
        "materials":[{{"extensions":{{"{EXTENSION}":{{"diffuseTransmissionFactor":0.5}}}}}}]}}"#
    );
    std::fs::write(&path, &json).expect("write model");
    let reader = crate::AssetReader::default();
    let read = crate::GltfLoader::read_for_pack(&reader, &path, json.as_bytes());
    let (model, left_out) = read.expect("load model");
    assert_eq!(model.materials[0].diffuse_transmission, 0.5);
    assert_eq!(left_out, ["extensions: KHR_lights_punctual"]);
}
