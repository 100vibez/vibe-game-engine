//! The handles of the picture of a sprite and of the sheet that it plays from.

use vibe_assets::{AssetNames, EncodedImage, Handle, Sheet};
use vibe_renderer::Sprite;

use super::NamesAssets;
use crate::asset_loading::{AssetHandles, Named};
use crate::sprite_animation::SpriteAnimation;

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

/// The handle of the sheet that the `SpriteAnimation` of an entity names.
///
/// One without a sheet has none. The picture of the sheet is not here: `SpriteAssets` has it
/// once the sprite shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteAnimationAssets {
    sheet: Handle<Sheet>,
}
vibe_core::component!(SpriteAnimationAssets);

impl SpriteAnimationAssets {
    /// The sheet.
    #[must_use]
    pub fn sheet(&self) -> Handle<Sheet> {
        self.sheet
    }
}

impl AssetHandles for SpriteAnimationAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(Named::Sheet(self.sheet.id()));
    }
}

impl NamesAssets for SpriteAnimation {
    type Handles = SpriteAnimationAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<SpriteAnimationAssets> {
        if self.sheet.trim().is_empty() {
            return None;
        }
        let sheet = names.handle(&self.sheet);
        Some(SpriteAnimationAssets { sheet })
    }
}
