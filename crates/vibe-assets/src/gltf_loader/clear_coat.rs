//! The clear coat of a material, `KHR_materials_clearcoat` (REQ-RND-152). The library that reads
//! glTF does not know this extension, so its block is read as plain JSON.

use serde_json::Value;

/// The name of the extension.
pub(super) const NAME: &str = "KHR_materials_clearcoat";

/// The clear coat that a material of a file has.
#[derive(Debug, Default, PartialEq)]
pub(super) struct ClearCoat {
    /// How much of the surface it covers.
    pub factor: f32,
    pub roughness: f32,
    /// The texture whose red is a factor of the coat and whose green is one of its roughness,
    /// and the set of texture coordinates that it is read with.
    pub texture: Option<(usize, u32)>,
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

/// The texture of the slot `name`, and its set of coordinates.
fn texture(block: &Value, name: &str) -> Option<(usize, u32)> {
    let info = block.get(name)?;
    let number = |name: &str| info.get(name).and_then(Value::as_u64);
    let index = usize::try_from(number("index")?).ok()?;
    let coordinates = u32::try_from(number("texCoord").unwrap_or(0)).ok()?;
    Some((index, coordinates))
}
