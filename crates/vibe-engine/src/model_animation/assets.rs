//! The handle of the file that the clips of a model come from.

use vibe_assets::{AssetNames, Handle, Model};

use super::ModelAnimation;
use crate::asset_handles::NamesAssets;
use crate::asset_loading::{AssetHandles, Named};

/// The handle of the model file that the [`ModelAnimation`] of an entity names.
///
/// One whose clips are in the file of the model that is shown has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelAnimationAssets {
    file: Handle<Model>,
}
vibe_core::component!(ModelAnimationAssets);

impl ModelAnimationAssets {
    /// The file with the clips.
    #[must_use]
    pub fn file(&self) -> Handle<Model> {
        self.file
    }
}

impl AssetHandles for ModelAnimationAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(Named::Model(self.file.id()));
    }
}

impl NamesAssets for ModelAnimation {
    type Handles = ModelAnimationAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<ModelAnimationAssets> {
        if self.file.trim().is_empty() {
            return None;
        }
        let file = names.handle(&self.file);
        Some(ModelAnimationAssets { file })
    }
}
