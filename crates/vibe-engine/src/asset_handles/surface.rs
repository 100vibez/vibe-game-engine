//! The handle of the file of a surface that a `Surface` names (ADR-0124).

use vibe_assets::{AssetNames, Handle};
use vibe_audio::{Surface, SurfaceSounds};

use super::NamesAssets;
use crate::asset_loading::{AssetHandles, Named};

/// The handle of the `.vsurface` file that the [`Surface`] of an entity names: what the
/// surface sounds like, in `Assets<SurfaceSounds>`. A surface without a file has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceAssets {
    sounds: Handle<SurfaceSounds>,
}
vibe_core::component!(SurfaceAssets);

impl SurfaceAssets {
    /// What the surface sounds like.
    #[must_use]
    pub fn sounds(&self) -> Handle<SurfaceSounds> {
        self.sounds
    }
}

impl AssetHandles for SurfaceAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(Named::Surface(self.sounds.id()));
    }
}

impl NamesAssets for Surface {
    type Handles = SurfaceAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<SurfaceAssets> {
        if self.file.trim().is_empty() {
            return None;
        }
        Some(SurfaceAssets {
            sounds: names.handle(&self.file),
        })
    }
}
