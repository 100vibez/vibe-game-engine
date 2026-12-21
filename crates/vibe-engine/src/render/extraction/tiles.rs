//! The layers of tile maps, as they are read from the world (REQ-RND-065).
//!
//! Only what a layer is made from is read: the tiles and the sheet are shared with their
//! stores, and nothing of the grid is copied.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use glam::{Mat4, Vec3};
use vibe_assets::{AssetId, AssetNames, Assets, EncodedImage, LoadState, Sheet, Tile, TileGrid};
use vibe_core::ecs::{Active, Entity, World};
use vibe_core::GlobalTransform;

use super::super::asset_paths;
use super::parallax::LayerShifts;
use super::sprites::{ExtractedSprites, PictureOfSprites};
use super::{between_steps, with_names, DrawnPlaces};
use crate::asset_loading::{self, Named};
use crate::tile_layer::TileLayer;

/// A visible layer whose tiles and sheet are loaded.
#[derive(Clone, Debug)]
pub(crate) struct LayerToDraw {
    pub entity: Entity,
    /// From the layer to the world.
    pub place: Mat4,
    /// How far the layer is drawn from its place, as it follows the camera by a part. The
    /// shader moves it, so that its blocks stay as they are.
    pub shift: Vec3,
    pub grid: Arc<TileGrid>,
    pub sheet: Arc<Sheet>,
    /// The tiles that the game set.
    pub changes: Arc<BTreeMap<[u32; 2], Option<Tile>>>,
    pub tile_size: [f32; 2],
    pub color: [f32; 4],
    /// The picture of the sheet in [`ExtractedSprites::pictures`].
    pub picture: u32,
    /// Whether the picture failed: the tiles are then white.
    pub picture_failed: bool,
}

/// A layer as it is read from the world.
type LayerInWorld<'a> = (Entity, &'a TileLayer, Option<&'a GlobalTransform>);

/// Reads the visible layers into `sprites`, with their pictures among those of the sprites.
/// Returns the tiles and the sheets that the layers name, for a world without the systems of
/// the assets. A layer whose tiles or sheet are not loaded is not drawn.
pub(crate) fn collect_tile_layers(world: &mut World, sprites: &mut ExtractedSprites) -> Vec<Named> {
    let mut query = world.query_filtered::<LayerInWorld<'static>, Active>();
    if query.iter(world).next().is_none() {
        return Vec::new();
    }
    let root = asset_paths::root_of(world);
    with_names(world, |world, names| {
        let moved = DrawnPlaces::of(world);
        let shifts = LayerShifts::of(world);
        let mut named = Vec::new();
        let visible = query.iter(world).filter(|(_, layer, _)| layer.visible);
        for (entity, layer, global) in visible {
            let found = find_assets(world, names, layer, &mut named);
            let Some((grid, sheet)) = found else {
                continue;
            };
            let name = sheet.picture();
            let picture = PictureOfSprites {
                id: asset_paths::texture_id(names, name),
                file: root.file_of(name),
            };
            sprites.layers.push(LayerToDraw {
                entity,
                place: between_steps::place_of(moved, entity, global),
                shift: LayerShifts::shift_of(shifts, entity),
                picture_failed: has_failed(world, picture.id),
                picture: place_of_picture(&mut sprites.pictures, picture),
                grid,
                sheet,
                changes: Arc::clone(layer.changes()),
                tile_size: layer.tile_size,
                color: layer.color,
            });
        }
        named
    })
}

/// Loads the tiles and the sheets that the visible layers name, in a world without the systems
/// of the assets, as the view of the editor is one: its first picture then shows the layers.
/// Returns what was named. The picture of a sheet is named by the extraction.
pub(crate) fn load_tile_assets(world: &mut World) -> Vec<Named> {
    let mut query = world.query_filtered::<&TileLayer, Active>();
    if query.iter(world).next().is_none() {
        return Vec::new();
    }
    let wanted = with_names(world, |world, names| {
        let mut wanted = Vec::new();
        for layer in query.iter(world).filter(|layer| layer.visible) {
            let map =
                named_by(&layer.map).map(|map| Named::Tiles(names.handle::<TileGrid>(map).id()));
            let sheet =
                named_by(&layer.sheet).map(|sheet| Named::Sheet(names.handle::<Sheet>(sheet).id()));
            wanted.extend(map.into_iter().chain(sheet));
        }
        let mut seen = HashSet::new();
        wanted.retain(|named| seen.insert(*named));
        wanted
    });
    asset_loading::load(world, &wanted);
    wanted
}

/// The tiles and the sheet of a layer, if both are loaded. Notes them in `named`.
fn find_assets(
    world: &World,
    names: &mut AssetNames,
    layer: &TileLayer,
    named: &mut Vec<Named>,
) -> Option<(Arc<TileGrid>, Arc<Sheet>)> {
    let grid = names.handle::<TileGrid>(named_by(&layer.map)?).id();
    let sheet = names.handle::<Sheet>(named_by(&layer.sheet)?).id();
    named.extend([Named::Tiles(grid), Named::Sheet(sheet)]);
    let grid = world.get_resource::<Assets<TileGrid>>()?.share(grid)?;
    let sheet = world.get_resource::<Assets<Sheet>>()?.share(sheet)?;
    Some((grid, sheet))
}

/// A path, if it names a file.
fn named_by(path: &str) -> Option<&str> {
    Some(path).filter(|path| !path.trim().is_empty())
}

fn has_failed(world: &World, picture: AssetId) -> bool {
    let images = world.get_resource::<Assets<EncodedImage>>();
    let state = images.map(|images| images.load_state(&vibe_assets::Handle::new(picture)));
    matches!(state, Some(LoadState::Failed(_)))
}

/// The place of a picture in the list of the frame, which gets it if it is not there.
fn place_of_picture(pictures: &mut Vec<PictureOfSprites>, picture: PictureOfSprites) -> u32 {
    if let Some(at) = pictures.iter().position(|known| known.id == picture.id) {
        return at as u32;
    }
    pictures.push(picture);
    (pictures.len() - 1) as u32
}
