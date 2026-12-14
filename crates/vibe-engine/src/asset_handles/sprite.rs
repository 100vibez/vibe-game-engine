//! The handle of the picture of a sprite.

use vibe_assets::{AssetNames, EncodedImage, Handle};
use vibe_renderer::Sprite;

use super::NamesAssets;
use crate::asset_loading::{AssetHandles, Named};

/// The handle of the picture that the `Sprite` of an entity names.
///
/// A sprite without a picture has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteAssets {
    picture: Handle<EncodedImage>,
}
vibe_core::component!(SpriteAssets);

impl SpriteAssets {
    /// The picture.
    #[must_use]
    pub fn picture(&self) -> Handle<EncodedImage> {
        self.picture
    }
}

impl AssetHandles for SpriteAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(Named::Image(self.picture.id()));
    }
}

impl NamesAssets for Sprite {
    type Handles = SpriteAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<SpriteAssets> {
        let picture = names.handle(self.picture.as_deref()?);
        Some(SpriteAssets { picture })
    }
}
