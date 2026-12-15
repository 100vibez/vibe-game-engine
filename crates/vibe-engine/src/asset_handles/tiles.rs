//! The handles of the tiles and the sheet of a layer of a tile map.

use vibe_assets::{AssetNames, Handle, Sheet, TileGrid};

use super::NamesAssets;
use crate::asset_loading::{AssetHandles, Named};
use crate::tile_layer::TileLayer;

/// The handles of the tiles and the sheet that the `TileLayer` of an entity names.
///
/// A layer that names neither has none. The picture of the sheet is loaded with the sheet, and
/// the entity waits for it too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileLayerAssets {
    map: Option<Handle<TileGrid>>,
    sheet: Option<Handle<Sheet>>,
}
vibe_core::component!(TileLayerAssets);

impl TileLayerAssets {
    /// The tiles.
    #[must_use]
    pub fn map(&self) -> Option<Handle<TileGrid>> {
        self.map
    }

    /// The sheet.
    #[must_use]
    pub fn sheet(&self) -> Option<Handle<Sheet>> {
        self.sheet
    }
}

impl AssetHandles for TileLayerAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        if let Some(map) = self.map {
            each(Named::Tiles(map.id()));
        }
        if let Some(sheet) = self.sheet {
            each(Named::Sheet(sheet.id()));
        }
    }
}

impl NamesAssets for TileLayer {
    type Handles = TileLayerAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<TileLayerAssets> {
        let map = named(&self.map).map(|map| names.handle(map));
        let sheet = named(&self.sheet).map(|sheet| names.handle(sheet));
        (map.is_some() || sheet.is_some()).then_some(TileLayerAssets { map, sheet })
    }
}

/// A path, if it names a file.
fn named(path: &str) -> Option<&str> {
    Some(path).filter(|path| !path.trim().is_empty())
}

#[cfg(all(test, feature = "physics-2d"))]
impl TileLayerAssets {
    /// The handles of a layer whose tiles a test put into `Assets<TileGrid>` itself.
    pub(crate) fn of_tiles(map: Handle<TileGrid>) -> Self {
        Self {
            map: Some(map),
            sheet: None,
        }
    }
}
