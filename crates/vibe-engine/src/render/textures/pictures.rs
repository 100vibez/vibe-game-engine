//! What a texture of a material shows, and where the bytes of its pictures are.

use std::sync::Arc;

use vibe_assets::gpu_texture::TextureContent;
use vibe_assets::{AssetId, EncodedImage, Model, PictureSettings};

/// The textures of a material: base colour, metallic and roughness, normal, emissive and
/// occlusion.
pub(in crate::render) type MaterialTextures = [Option<TextureId>; 5];

/// The textures of a material with what each holds. The picture of a clear coat takes the slot
/// of the occlusion, and has three channels (ADR-0223).
pub(in crate::render) fn with_contents(
    textures: &MaterialTextures,
) -> impl Iterator<Item = (Option<TextureId>, TextureContent)> + use<> {
    let slots = (*textures).into_iter().zip(MATERIAL_CONTENTS);
    slots.map(|(id, content)| match id {
        Some(TextureId::Coat(..)) => (id, TextureContent::Color),
        _ => (id, content),
    })
}

/// What each texture of a material holds, in the order of [`MaterialTextures`].
pub(in crate::render) const MATERIAL_CONTENTS: [TextureContent; 5] = [
    TextureContent::Color,
    TextureContent::MetallicRoughness,
    TextureContent::Normal,
    TextureContent::Color,
    TextureContent::Occlusion,
];

/// A picture: in a file of its own, or inside the file of a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::render) enum Picture {
    /// A picture in a file of its own, by its handle.
    File(AssetId),
    /// A picture of a model, by the handle of the model, the number of the copy of the model
    /// that shows it, and the index of the image in it. The number tells the pictures of a
    /// copy from those of the copy before, which is drawn until all of the new one is there
    /// (REQ-ASSET-030).
    InModel(AssetId, u32, usize),
}

/// What a texture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::render) enum TextureId {
    /// A picture in a file of its own, by its handle.
    File(AssetId),
    /// A picture of a model: the handle of the model, the number of its copy and the index of
    /// the image in it, as in [`Picture::InModel`].
    InModel(AssetId, u32, usize),
    /// The roughness of the first picture, whose smaller sizes have the spread of the normal
    /// map in the second (ADR-0098).
    Spread(Picture, Picture),
    /// Linear transmission in alpha, with the optional emission in RGB.
    Glass(Picture, Option<Picture>),
    /// The clear coat of the first picture in green and blue, with the optional occlusion in
    /// red (ADR-0223).
    Coat(Picture, Option<Picture>),
    /// The colour of a picture for a material that cuts holes at this alpha, a byte: its
    /// smaller sizes cover what the full size covers (REQ-RND-154).
    Cutout(Picture, u8),
}

impl TextureId {
    /// The roughness of `roughness` with the spread of `normals`, if both are one picture.
    pub(in crate::render) fn spread(roughness: Self, normals: Self) -> Option<Self> {
        Some(Self::Spread(roughness.picture()?, normals.picture()?))
    }

    /// The picture of a texture that shows one.
    pub(in crate::render) fn picture(self) -> Option<Picture> {
        match self {
            Self::File(asset) => Some(Picture::File(asset)),
            Self::InModel(model, copy, image) => Some(Picture::InModel(model, copy, image)),
            Self::Spread(..) | Self::Glass(..) | Self::Coat(..) | Self::Cutout(..) => None,
        }
    }

    /// The pictures that the texture is made from.
    pub(in crate::render) fn pictures(self) -> [Option<Picture>; 2] {
        match self {
            Self::Spread(roughness, normals) => [Some(roughness), Some(normals)],
            Self::Glass(map, other) | Self::Coat(map, other) => [Some(map), other],
            Self::Cutout(picture, _) => [Some(picture), None],
            _ => [self.picture(), None],
        }
    }
}

/// The textures of a material whose pictures are files of their own, in the order of
/// [`MaterialTextures`]. The roughness gets the spread of the normal map when both are there.
pub(in crate::render) fn of_files(files: [Option<AssetId>; 5]) -> MaterialTextures {
    let mut textures = files.map(|file| file.map(TextureId::File));
    if let (Some(roughness), Some(normals)) = (textures[1], textures[2]) {
        textures[1] = TextureId::spread(roughness, normals);
    }
    textures
}

/// Where the bytes of a picture are. A thread keeps it while it makes the textures; nothing
/// is copied for that.
pub(in crate::render) enum PictureSource {
    /// A picture of the store.
    File(EncodedImage),
    /// A picture inside the file of a model: the model, and the index of the texture.
    InModel(Arc<Model>, usize),
}

impl PictureSource {
    /// The bytes of the picture, as its file has them.
    pub(super) fn bytes(&self) -> &[u8] {
        match self {
            Self::File(picture) => picture.bytes(),
            Self::InModel(scene, texture) => &scene.textures[*texture].data,
        }
    }

    /// How textures are made from the picture and read.
    pub(super) fn settings(&self) -> PictureSettings {
        match self {
            Self::File(picture) => picture.settings(),
            Self::InModel(scene, _) => scene.picture_settings,
        }
    }
}
