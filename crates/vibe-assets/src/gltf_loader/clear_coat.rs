//! The clear coat of a material, `KHR_materials_clearcoat` (REQ-RND-152). The library that reads
//! glTF does not know this extension, so its block is read as plain JSON.

use serde_json::Value;

use super::materials::{placement, InFile, Transform};

/// The name of the extension.
pub(super) const NAME: &str = "KHR_materials_clearcoat";

/// The clear coat that a material of a file has.
#[derive(Debug, Default, PartialEq)]
pub(super) struct ClearCoat {
    /// How much of the surface it covers.
    pub factor: f32,
    pub roughness: f32,
    /// The texture whose red is a factor of the coat and whose green is one of its roughness.
    pub texture: Option<InFile>,
    /// What the block has that a model does not carry.
    pub left_out: Vec<&'static str>,
}

/// Reads the clear coat of a material. A material without the extension has none.
pub(super) fn of(material: &gltf::Material) -> ClearCoat {
    let Some(block) = material.extension_value(NAME) else {
        return ClearCoat::default();
    };
    let factor = |name: &str| {
        let value = block.get(name).and_then(Value::as_f64).unwrap_or(0.0);
        #[allow(clippy::cast_possible_truncation)]
        let value = value as f32;
        value.clamp(0.0, 1.0)
    };
    let covers = texture(block, "clearcoatTexture");
    let roughens = texture(block, "clearcoatRoughnessTexture");
    let mut left_out = Vec::new();
    // One slot holds both, as the extension lays their channels out for one picture.
    let same = covers == roughens;
    if !same {
        left_out.push("clear coat textures that are not one for the coat and its roughness");
    }
    if block.get("clearcoatNormalTexture").is_some() {
        left_out.push("normal maps of clear coats");
    }
    ClearCoat {
        factor: factor("clearcoatFactor"),
        roughness: factor("clearcoatRoughnessFactor"),
        texture: covers.filter(|_| same),
        left_out,
    }
}

/// The texture of the slot `name`, with its place on the mesh.
fn texture(block: &Value, name: &str) -> Option<InFile> {
    let info = block.get(name)?;
    // No number of glTF is larger than 32 bits, and a pack keeps no larger one.
    let number = |value: &Value| u32::try_from(value.as_u64()?).ok();
    let index = number(info.get("index")?)?;
    let coordinates = info.get("texCoord").map_or(Some(0), number)?;
    let extensions = info.get("extensions");
    let transform = extensions.and_then(|all| all.get("KHR_texture_transform"));
    Some((
        usize::try_from(index).ok()?,
        placement(coordinates, Transform::among(transform)),
    ))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::GltfLoader;
    use crate::{AssetReader, ModelMaterial, TexturePlacement, TextureSlot};

    /// Reads a file with one material, whose clear coat is `block`, and names what is left out.
    fn read(block: &str) -> (ModelMaterial, Vec<String>) {
        let file = format!(
            r#"{{"asset":{{"version":"2.0"}},"extensionsUsed":["{0}"],"extensionsRequired":["{0}"],
            "images":[{{"uri":"a.png"}},{{"uri":"b.png"}}],
            "textures":[{{"source":0}},{{"source":1}}],
            "materials":[{{"extensions":{{"{0}":{block}}}}}]}}"#,
            super::NAME
        );
        let (reader, path) = (AssetReader::default(), Path::new("coat.gltf"));
        let (mut model, left_out) =
            GltfLoader::read_for_pack(&reader, path, file.as_bytes()).expect("the file is read");
        (model.materials.remove(0), left_out)
    }

    fn values(material: &ModelMaterial) -> (f32, f32, Option<usize>) {
        let (coat, roughness) = (material.clearcoat, material.clearcoat_roughness);
        (coat, roughness, material.clearcoat_texture_index)
    }

    // REQ-RND-152, criterion 1
    #[test]
    fn req_rnd_152_a_model_gets_the_coat_of_its_file() {
        let nothing = Vec::<String>::new();
        for (block, expected) in [
            (
                r#"{"clearcoatFactor":0.35,"clearcoatRoughnessFactor":0.08}"#,
                (0.35, 0.08, None),
            ),
            // The extension says that a factor that is not named is 0.
            ("{}", (0.0, 0.0, None)),
            (r#"{"clearcoatRoughnessFactor":0.1}"#, (0.0, 0.1, None)),
            (
                r#"{"clearcoatFactor":7,"clearcoatRoughnessFactor":-1}"#,
                (1.0, 0.0, None),
            ),
            (
                r#"{"clearcoatFactor":1,"clearcoatTexture":{"index":1},"clearcoatRoughnessTexture":{"index":1}}"#,
                (1.0, 0.0, Some(1)),
            ),
        ] {
            let (material, left_out) = read(block);
            assert_eq!(values(&material), expected, "{block}");
            assert_eq!(left_out, nothing, "{block}");
        }
        assert_eq!(values(&ModelMaterial::default()), (0.0, 0.0, None));
    }

    // REQ-RND-152, criterion 2
    #[test]
    fn req_rnd_152_the_picture_of_a_coat_has_its_place_on_the_mesh() {
        let coat = |cover: &str, rough: &str| {
            read(&format!(
                r#"{{"clearcoatFactor":1,"clearcoatTexture":{{"index":1{cover}}},
                "clearcoatRoughnessTexture":{{"index":1{rough}}}}}"#
            ))
        };
        let placed = r#","extensions":{"KHR_texture_transform":
            {"offset":[0.5,0.25],"rotation":1.5,"scale":[2,4],"texCoord":1}}"#;
        let (material, left_out) = coat(placed, placed);
        assert_eq!(material.clearcoat_texture_index, Some(1));
        let expected = TexturePlacement {
            coordinates: 1,
            offset: [0.5, 0.25],
            rotation: 1.5,
            scale: [2.0, 4.0],
        };
        assert_eq!(material.placement(TextureSlot::ClearCoat), expected);
        assert!(left_out.is_empty(), "{left_out:?}");

        // One picture that lies in two ways is not one for the coat and its roughness.
        let (material, left_out) = coat(placed, "");
        assert_eq!(material.clearcoat_texture_index, None);
        assert_eq!(left_out.len(), 1, "{left_out:?}");

        // Two ways to say the same place are one.
        for (one, other) in [
            (
                r#","texCoord":1"#,
                r#","extensions":{"KHR_texture_transform":{"texCoord":1}}"#,
            ),
            ("", r#","extensions":{"KHR_texture_transform":{}}"#),
        ] {
            let (material, left_out) = coat(one, other);
            assert_eq!(material.clearcoat_texture_index, Some(1), "{other}");
            assert!(left_out.is_empty(), "{left_out:?}");
        }

        // A set that is no number does not become the first one.
        for set in ["4294967296", "-1", "\"0\""] {
            let broken =
                format!(r#","extensions":{{"KHR_texture_transform":{{"texCoord":{set}}}}}"#);
            let (material, _) = coat(&broken, &broken);
            assert_eq!(material.clearcoat_texture_index, None, "{set}");
        }

        // A mesh carries the first two sets of coordinates.
        let third = r#","texCoord":2"#;
        assert_eq!(coat(third, third).0.clearcoat_texture_index, None);
    }

    // REQ-RND-152, criterion 1: a number that is too large for a pack would name another
    // texture there.
    #[test]
    fn req_rnd_152_a_broken_reference_to_a_texture_names_none() {
        for reference in [
            r#"{"index":2}"#,
            r#"{"index":4294967296}"#,
            r#"{"index":-1}"#,
            r#"{"texCoord":0}"#,
            r#"{"index":0,"texCoord":"0"}"#,
        ] {
            let (material, _) = read(&format!(
                r#"{{"clearcoatFactor":1,"clearcoatTexture":{reference},"clearcoatRoughnessTexture":{reference}}}"#
            ));
            assert_eq!(values(&material), (1.0, 0.0, None), "{reference}");
        }
    }

    // REQ-RND-152, criterion 1: both ways to read a file take one that requires the coat, and
    // still refuse one that requires what nobody knows.
    #[test]
    fn req_rnd_152_a_file_may_require_the_coat() {
        let requires = |name: &str| {
            format!(
                r#"{{"asset":{{"version":"2.0"}},"extensionsUsed":["{name}"],"extensionsRequired":["{name}"]}}"#
            )
        };
        assert!(GltfLoader::load_from_bytes(requires(super::NAME).as_bytes()).is_ok());
        assert!(GltfLoader::load_glb_from_bytes(requires(super::NAME).as_bytes()).is_ok());
        assert!(GltfLoader::load_from_bytes(requires("EXT_unknown").as_bytes()).is_err());
    }

    // REQ-RND-152, criterion 1
    #[test]
    fn req_rnd_152_the_build_names_what_it_leaves_out_of_a_coat() {
        let (material, left_out) = read(
            r#"{"clearcoatFactor":1,"clearcoatTexture":{"index":0},"clearcoatNormalTexture":{"index":1}}"#,
        );
        assert_eq!(values(&material), (1.0, 0.0, None));
        assert_eq!(
            left_out,
            [
                "clear coat textures that are not one for the coat and its roughness: 1",
                "normal maps of clear coats: 1"
            ]
        );
        let (material, left_out) = read(
            r#"{"clearcoatFactor":1,"clearcoatTexture":{"index":0},"clearcoatRoughnessTexture":{"index":1}}"#,
        );
        assert_eq!(material.clearcoat_texture_index, None);
        assert_eq!(left_out.len(), 1, "{left_out:?}");
    }
}
