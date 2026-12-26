//! Makes the colliders of the layers with `TileColliders`, and makes them again on the lines
//! of the grid around a tile that changed.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use glam::{Mat4, Vec2};
use vibe_assets::{AssetId, Assets, Tile, TileGrid};
use vibe_core::components::Parent;
use vibe_core::ecs::{Commands, Entity, Query, Res, ResMut};
use vibe_core::Transform;
use vibe_physics_2d::{Collider, ColliderShape, OneWay};

use super::outline::{ends, lines_around, Grid, Line, Piece};
use super::TileColliders;
use crate::asset_handles::TileLayerAssets;
use crate::tile_layer::TileLayer;

/// The tiles that a game set in a layer.
type Changes = Arc<BTreeMap<[u32; 2], Option<Tile>>>;

/// What all colliders of a layer depend on. When it changes, they are all made again.
#[derive(Clone, Copy, PartialEq)]
struct Basis {
    grid: AssetId,
    tile: Vec2,
    friction: u32,
    one_way: bool,
    place: Mat4,
}

/// The colliders of one layer: an entity for each line of the grid that has pieces of the
/// outline, with those pieces.
struct Made {
    basis: Basis,
    /// The tiles that the colliders were made from. A game can put others under the same
    /// handle, or change them in place; the store then holds other data than this.
    data: Arc<TileGrid>,
    /// The changes of the game that the colliders show. A clone of the list of the layer,
    /// so that the first change after it makes a list of its own.
    changes: Changes,
    lines: BTreeMap<Line, (Vec<Piece>, Entity)>,
}

/// The colliders of every layer with `TileColliders`, by the entity of the layer.
#[derive(Default)]
pub(crate) struct MadeColliders(HashMap<Entity, Made>);
vibe_core::resource!(MadeColliders);

/// What the system reads of one layer.
struct Layer<'a> {
    entity: Entity,
    tiles: &'a TileLayer,
    grid: &'a Arc<TileGrid>,
}

impl Layer<'_> {
    /// Its grid, with the tiles that the game set.
    fn solid(&self) -> Grid<impl Fn(u32, u32) -> bool + '_> {
        Grid {
            columns: self.grid.columns(),
            rows: self.grid.rows(),
            solid: |column, row| self.tiles.tile(self.grid.as_ref(), column, row).is_some(),
        }
    }
}

/// Makes the colliders of a layer with [`TileColliders`] once its tiles are loaded, all of
/// them again when its tiles, the size of a tile, its friction or its `Transform` change,
/// and those on the four lines around each tile that the game made solid or empty. When the
/// game puts other tiles under the handle, those on the lines whose outline differs. Removes
/// them when the layer loses the component or is removed.
pub(crate) fn make_tile_colliders(
    mut commands: Commands,
    mut made: ResMut<MadeColliders>,
    grids: Res<Assets<TileGrid>>,
    layers: Query<(
        Entity,
        &TileLayer,
        &TileLayerAssets,
        &TileColliders,
        Option<&Transform>,
    )>,
) {
    let mut present = HashSet::new();
    for (entity, tiles, files, colliders, place) in layers.iter() {
        present.insert(entity);
        let place = place.map_or(Mat4::IDENTITY, Transform::to_matrix);
        let map = files.map();
        let grid = map.and_then(|map| grids.share(map.id()));
        let basis = map.and_then(|map| basis(map.id(), tiles, colliders, place));
        let (Some(grid), Some(basis)) = (grid, basis) else {
            // Kept while the tiles that they show are loaded again; removed when the layer
            // shows other tiles, or cannot be placed.
            let other =
                |old: &Made| basis.is_none() || map.map(|map| map.id()) != Some(old.basis.grid);
            if made.0.get(&entity).is_some_and(other) {
                remove(&mut made, &mut commands, entity);
            }
            continue;
        };
        let layer = Layer {
            entity,
            tiles,
            grid: &grid,
        };
        match made.0.get_mut(&entity) {
            Some(old) if old.basis == basis => old.follow_changes(&mut commands, &layer),
            _ => {
                remove(&mut made, &mut commands, entity);
                let new = Made::new(&mut commands, &layer, basis);
                made.0.insert(entity, new);
            }
        }
    }
    let gone: Vec<Entity> = made
        .0
        .keys()
        .filter(|e| !present.contains(e))
        .copied()
        .collect();
    for entity in gone {
        remove(&mut made, &mut commands, entity);
    }
}

/// What the colliders of a layer are made from, or `None` when the layer cannot be placed:
/// a size of a tile that is not two finite numbers above 0, or a place that is not finite.
fn basis(
    grid: AssetId,
    tiles: &TileLayer,
    colliders: &TileColliders,
    place: Mat4,
) -> Option<Basis> {
    let tile = Vec2::from(tiles.tile_size);
    let fits = tile.is_finite() && tile.min_element() > 0.0 && place.is_finite();
    fits.then_some(Basis {
        grid,
        tile,
        friction: colliders.friction.to_bits(),
        one_way: colliders.one_way,
        place,
    })
}

/// Removes the colliders of a layer.
fn remove(made: &mut MadeColliders, commands: &mut Commands, layer: Entity) {
    let Some(old) = made.0.remove(&layer) else {
        return;
    };
    for (_, entity) in old.lines.into_values() {
        commands.despawn(entity);
    }
}

impl Made {
    /// The colliders of the whole outline.
    fn new(commands: &mut Commands, layer: &Layer, basis: Basis) -> Self {
        let mut made = Self {
            basis,
            data: Arc::clone(layer.grid),
            changes: Arc::clone(layer.tiles.changes()),
            lines: BTreeMap::new(),
        };
        let solid = layer.solid();
        for line in solid.lines() {
            let pieces = made.pieces(&solid, line);
            made.remake_line(commands, layer.entity, line, pieces);
        }
        log::debug!(
            "made {} colliders for the tiles of {:?}",
            made.lines.len(),
            layer.entity
        );
        made
    }

    /// Makes again the colliders of the lines whose outline differs: around the tiles that
    /// the game set in the layer, or on any line when the store holds another grid.
    fn follow_changes(&mut self, commands: &mut Commands, layer: &Layer) {
        if !Arc::ptr_eq(&self.data, layer.grid) {
            self.follow_grid(commands, layer);
            return;
        }
        let now = layer.tiles.changes();
        if Arc::ptr_eq(&self.changes, now) {
            return;
        }
        let changed = changed_tiles(&self.changes, now, layer.grid);
        let lines: BTreeSet<Line> = changed
            .into_iter()
            .flat_map(|[column, row]| lines_around(column, row))
            .collect();
        self.remake_lines(commands, layer, lines);
    }

    /// Follows another grid under the handle of the layer, which can have another size.
    fn follow_grid(&mut self, commands: &mut Commands, layer: &Layer) {
        let mut lines: BTreeSet<Line> = self.lines.keys().copied().collect();
        lines.extend(layer.solid().lines());
        self.data = Arc::clone(layer.grid);
        self.remake_lines(commands, layer, lines);
    }

    /// Makes again the colliders of those of the lines whose pieces differ.
    fn remake_lines(&mut self, commands: &mut Commands, layer: &Layer, lines: BTreeSet<Line>) {
        self.changes = Arc::clone(layer.tiles.changes());
        let solid = layer.solid();
        for line in lines {
            let pieces = self.pieces(&solid, line);
            self.remake_line(commands, layer.entity, line, pieces);
        }
    }

    /// The pieces of the outline on a line that are colliders: all of them, or for one-way
    /// tiles the upper edges, which have solid tiles under them.
    fn pieces<F: Fn(u32, u32) -> bool>(&self, solid: &Grid<F>, line: Line) -> Vec<Piece> {
        let mut pieces = solid.pieces_on(line);
        if self.basis.one_way {
            let upper = |piece: &Piece| matches!(line, Line::Across(_)) && !piece.solid_before;
            pieces.retain(upper);
        }
        pieces
    }

    /// Gives a line the collider of the pieces `now`: the one it has with a new shape, a new
    /// one, or none when it has no pieces. Nothing changes when the pieces are the same.
    fn remake_line(&mut self, commands: &mut Commands, layer: Entity, line: Line, now: Vec<Piece>) {
        let before = self.lines.remove(&line);
        if now.is_empty() {
            if let Some((_, entity)) = before {
                commands.despawn(entity);
            }
            return;
        }
        let entity = match before {
            Some((pieces, entity)) if pieces == now => entity,
            Some((_, entity)) => {
                commands.insert(entity, self.collider(line, &now));
                entity
            }
            None => {
                let collider = self.collider(line, &now);
                let entity = commands.spawn((Transform::IDENTITY, Parent(layer), collider));
                if self.basis.one_way {
                    commands.insert(entity, OneWay::default());
                }
                entity
            }
        };
        self.lines.insert(line, (now, entity));
    }

    /// A static collider of the pieces of a line, in the plane of the layer.
    fn collider(&self, line: Line, pieces: &[Piece]) -> Collider {
        let segments = pieces.iter().map(|piece| {
            let (a, b) = ends(line, *piece, self.basis.tile);
            [a, b]
        });
        let shape = ColliderShape::Segments {
            segments: segments.collect(),
        };
        Collider::new(shape).with_friction(f32::from_bits(self.basis.friction))
    }
}

/// The tiles of the grid that are solid in one list of changes and not in the other.
fn changed_tiles(before: &Changes, now: &Changes, grid: &TileGrid) -> Vec<[u32; 2]> {
    let solid = |changes: &Changes, &[column, row]: &[u32; 2]| match changes.get(&[column, row]) {
        Some(tile) => tile.is_some(),
        None => grid.tile(column, row).is_some(),
    };
    let inside = |[column, row]: &&[u32; 2]| *column < grid.columns() && *row < grid.rows();
    let cells = before.keys().chain(now.keys()).filter(inside);
    cells
        .filter(|cell| solid(before, cell) != solid(now, cell))
        .copied()
        .collect()
}
