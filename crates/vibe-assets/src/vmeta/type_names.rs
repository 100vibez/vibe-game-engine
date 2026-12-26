//! The names of the kinds of assets in a `.vmeta` file.

use crate::path::AssetTypeId;

/// Convert an `AssetTypeId` to its string representation for .vmeta files.
pub(super) fn asset_type_id_to_string(asset_type_id: AssetTypeId) -> String {
    match asset_type_id {
        AssetTypeId::Texture2D => "texture2d",
        AssetTypeId::TextureCube => "texturecube",
        AssetTypeId::Mesh => "mesh",
        AssetTypeId::Material => "material",
        AssetTypeId::Shader => "shader",
        AssetTypeId::Audio => "audio",
        AssetTypeId::Scene => "scene",
        AssetTypeId::Font => "font",
        AssetTypeId::SpriteSheet => "spritesheet",
        AssetTypeId::TileMap => "tilemap",
        AssetTypeId::Surface => "surface",
        AssetTypeId::Animation => "animation",
        AssetTypeId::BufferBlob => "buffer",
        AssetTypeId::Unknown => "unknown",
    }
    .to_string()
}

/// Parse an asset type string from a .vmeta file to `AssetTypeId`.
pub(super) fn string_to_asset_type_id(s: &str) -> AssetTypeId {
    match s.to_lowercase().as_str() {
        "texture2d" | "texture" => AssetTypeId::Texture2D,
        "texturecube" | "cubemap" => AssetTypeId::TextureCube,
        "mesh" | "model" => AssetTypeId::Mesh,
        "material" => AssetTypeId::Material,
        "shader" | "script" => AssetTypeId::Shader,
        "audio" | "sound" => AssetTypeId::Audio,
        "scene" => AssetTypeId::Scene,
        "font" => AssetTypeId::Font,
        "spritesheet" => AssetTypeId::SpriteSheet,
        "tilemap" => AssetTypeId::TileMap,
        "surface" => AssetTypeId::Surface,
        "animation" | "anim" => AssetTypeId::Animation,
        "buffer" | "blob" => AssetTypeId::BufferBlob,
        _ => AssetTypeId::Unknown,
    }
}
