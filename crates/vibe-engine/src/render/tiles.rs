//! The layers of tile maps on the GPU: each cut into blocks, whose rows are made once and
//! again only when a tile of the block changes (REQ-RND-065,
//! `docs/decisions/ADR-0081-tile-maps.md`).

mod rows;

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use vibe_assets::{Sheet, Tile, TileGrid};
use vibe_core::ecs::Entity;
use vibe_renderer::objects::BlendOrder;
use vibe_renderer::{Frustum, SpriteBlock, SpriteRun, SpriteShift};

use super::extraction::{CameraData, LayerToDraw};
use rows::{rows_of, Axes};

/// The tiles of a block in each direction: 16 x 16 = 256 tiles, 17 KB of rows. Chosen from a
/// measurement, in ADR-0081.
pub(super) const BLOCK_TILES: u32 = 16;

type Changes = Arc<BTreeMap<[u32; 2], Option<Tile>>>;

/// The layers of the frame before, by their entities. A world without a tile map has none.
pub(super) struct SceneTiles {
    layers: HashMap<Entity, Layer>,
    /// The layers that were not drawn because of a number that means nothing.
    wrong: HashSet<Entity>,
    /// The tiles of a block in each direction.
    block_tiles: u32,
    /// The blocks whose rows were made in the last frame, for tests and measurements.
    pub made: usize,
}

impl Default for SceneTiles {
    fn default() -> Self {
        Self {
            layers: HashMap::new(),
            wrong: HashSet::new(),
            block_tiles: BLOCK_TILES,
            made: 0,
        }
    }
}

/// A layer on the GPU, and what it was made from.
struct Layer {
    grid: Arc<TileGrid>,
    sheet: Arc<Sheet>,
    changes: Changes,
    axes: Axes,
    color: [f32; 4],
    /// Row by row. `None` for a block without tiles.
    blocks: Vec<Option<Block>>,
    /// The number of blocks in a row of blocks.
    across: u32,
    /// Whether a cell that the sheet does not have was reported.
    is_reported: bool,
    /// How far it is drawn from its place, in this frame and the frame before, as it follows
    /// the camera by a part.
    shift: SpriteShift,
}

struct Block {
    rows: SpriteBlock,
    /// Its corners in the world.
    corners: [Vec3; 4],
}

/// A block that the camera sees.
pub(super) struct BlockToDraw {
    /// Its depth along the view, and its layer.
    pub key: (f32, Entity),
    /// Its place in the layer, for the order of blocks at the same depth.
    pub index: u32,
    /// The picture of its layer, in the pictures of the frame.
    pub picture: u32,
    pub rows: SpriteBlock,
    /// How far from its place it is drawn.
    pub shift: SpriteShift,
}

impl SceneTiles {
    /// Makes the rows of the blocks that are new or changed, and forgets the layers that are
    /// not in `layers`.
    pub fn update(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), layers: &[LayerToDraw]) {
        self.made = 0;
        let shown: HashSet<Entity> = layers.iter().map(|layer| layer.entity).collect();
        self.layers.retain(|entity, _| shown.contains(entity));
        let wrong_before = std::mem::take(&mut self.wrong);
        for layer in layers {
            let axes = match Axes::of(&layer.place, layer.tile_size) {
                Ok(axes) => axes,
                Err(reason) => {
                    self.forget_wrong(layer.entity, reason, &wrong_before);
                    continue;
                }
            };
            let known = self.layers.remove(&layer.entity);
            // A layer that was not drawn in the frame before has not moved.
            let before = known
                .as_ref()
                .map_or(layer.shift, |known| known.shift.now.into());
            let mut updated = match known {
                Some(known) if known.is_made_from(layer, &axes) => {
                    self.with_changes(gpu, known, layer)
                }
                known => self.made_new(gpu, layer, axes, known),
            };
            updated.shift = SpriteShift {
                now: layer.shift.to_array(),
                before: before.to_array(),
            };
            self.layers.insert(layer.entity, updated);
        }
    }

    /// Forgets a layer that cannot be drawn. The log says why once, until it can be drawn.
    fn forget_wrong(&mut self, entity: Entity, reason: &str, wrong_before: &HashSet<Entity>) {
        if !wrong_before.contains(&entity) {
            log::warn!("The tile layer of entity {entity:?} is not drawn: {reason}");
        }
        self.wrong.insert(entity);
        self.layers.remove(&entity);
    }

    /// The blocks that the camera sees, in their order from the back to the front. `beside` is how
    /// far beside the picture they count, as a part of half its height.
    pub fn visible(
        &self,
        layers: &[LayerToDraw],
        camera: &CameraData,
        beside: f32,
    ) -> Vec<BlockToDraw> {
        let part = 1.0 / (1.0 + beside);
        let wide = Mat4::from_scale(Vec3::new(part, part, 1.0));
        let frustum = Frustum::from_view_proj(&(wide * camera.projection * camera.view));
        let order = BlendOrder::of(&camera.view);
        let mut seen = Vec::new();
        for layer in layers {
            let Some(known) = self.layers.get(&layer.entity) else {
                continue;
            };
            let blocks = (0..).zip(&known.blocks);
            let blocks = blocks.filter_map(|(index, block)| Some((index, block.as_ref()?)));
            // The blocks are seen where they are drawn.
            let drawn = |block: &Block| block.corners.map(|corner| corner + layer.shift);
            for (index, block) in blocks.filter(|(_, block)| is_seen(&frustum, &drawn(block))) {
                let corners = drawn(block);
                let middle = (corners[0] + corners[3]) * 0.5;
                seen.push(BlockToDraw {
                    key: (order.depth(middle), layer.entity),
                    index,
                    picture: layer.picture,
                    rows: block.rows.clone(),
                    shift: known.shift,
                });
            }
        }
        seen.sort_by(|a, b| BlendOrder::compare(a.key, b.key).then(a.index.cmp(&b.index)));
        seen
    }

    /// A layer with all its blocks made, into the buffers of the layer that it was before
    /// where they fit.
    fn made_new(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        layer: &LayerToDraw,
        axes: Axes,
        before: Option<Layer>,
    ) -> Layer {
        let size = self.block_tiles;
        let across = layer.grid.columns().div_ceil(size);
        let count = across * layer.grid.rows().div_ceil(size);
        let mut old = before.map(|before| before.blocks).unwrap_or_default();
        old.resize_with(count as usize, || None);
        let mut made = Layer {
            grid: Arc::clone(&layer.grid),
            sheet: Arc::clone(&layer.sheet),
            changes: Arc::clone(&layer.changes),
            axes,
            color: layer.color,
            blocks: Vec::with_capacity(count as usize),
            across,
            is_reported: false,
            shift: SpriteShift::default(),
        };
        for (index, old) in (0..count).zip(old) {
            let block = made.remade(gpu, layer, index, size, old);
            made.blocks.push(block);
        }
        self.made += made.blocks.len();
        made
    }

    /// The layer with the blocks made again whose tiles the game changed.
    fn with_changes(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        mut known: Layer,
        layer: &LayerToDraw,
    ) -> Layer {
        if Arc::ptr_eq(&known.changes, &layer.changes) {
            return known;
        }
        let size = self.block_tiles;
        let changed = changed_places(&known.changes, &layer.changes);
        let mut blocks: Vec<u32> = changed
            .into_iter()
            .filter(|[column, row]| *column < layer.grid.columns() && *row < layer.grid.rows())
            .map(|[column, row]| row / size * known.across + column / size)
            .collect();
        blocks.sort_unstable();
        blocks.dedup();
        for index in blocks {
            let block = known.blocks[index as usize].take();
            known.blocks[index as usize] = known.remade(gpu, layer, index, size, block);
            self.made += 1;
        }
        known.changes = Arc::clone(&layer.changes);
        known
    }
}

impl Layer {
    /// Whether everything but the changes of the game is what the layer was made from.
    fn is_made_from(&self, layer: &LayerToDraw, axes: &Axes) -> bool {
        Arc::ptr_eq(&self.grid, &layer.grid)
            && Arc::ptr_eq(&self.sheet, &layer.sheet)
            && self.color == layer.color
            && self.axes == *axes
    }

    /// The first column and row of a block.
    fn first_of(&self, index: u32, size: u32) -> [u32; 2] {
        [index % self.across * size, index / self.across * size]
    }

    /// Makes the rows of a block, into the buffer that it had when they are as many.
    fn remade(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        layer: &LayerToDraw,
        index: u32,
        size: u32,
        before: Option<Block>,
    ) -> Option<Block> {
        let first = self.first_of(index, size);
        let (rows, missing) = rows_of(layer, &self.axes, first, size);
        if let Some(cell) = missing.filter(|_| !self.is_reported) {
            self.is_reported = true;
            log::warn!(
                "The tile layer of entity {:?} shows cell {cell}, which its sheet does not have. \
                 Such tiles are left out",
                layer.entity
            );
        }
        let rows = match before {
            Some(before) => before.rows.rewrite(gpu, &rows),
            None => SpriteBlock::new(gpu, &rows),
        }?;
        let [x, y] = first.map(|first| first as f32);
        let [x_end, y_end] = [
            (first[0] + size).min(layer.grid.columns()) as f32,
            (first[1] + size).min(layer.grid.rows()) as f32,
        ];
        let point = |x, y| self.axes.point(x, y);
        let corners = [
            point(x, y),
            point(x_end, y),
            point(x, y_end),
            point(x_end, y_end),
        ];
        Some(Block { rows, corners })
    }
}

/// The places whose tile differs between two sets of changes.
fn changed_places(before: &Changes, now: &Changes) -> Vec<[u32; 2]> {
    let added = now
        .iter()
        .filter(|(place, tile)| before.get(*place) != Some(*tile));
    let removed = before.keys().filter(|place| !now.contains_key(*place));
    added
        .map(|(place, _)| *place)
        .chain(removed.copied())
        .collect()
}

/// Whether a part of a flat block, with these corners, can be in the view.
fn is_seen(frustum: &Frustum, corners: &[Vec3; 4]) -> bool {
    let outside = |plane: &vibe_renderer::FrustumPlane| {
        corners
            .iter()
            .all(|corner| plane.signed_distance(*corner) < 0.0)
    };
    !frustum.planes.iter().any(outside)
}

/// Puts the runs of the blocks between those of the sprites, by their order. `sprites` has the
/// depth and the entity of each row of the sprites, in the order of the rows.
pub(super) fn between_sprites(
    runs: Vec<SpriteRun>,
    sprites: &[(f32, Entity)],
    blocks: Vec<((f32, Entity), SpriteRun)>,
) -> Vec<SpriteRun> {
    let ranges: Vec<Range<u32>> = runs.iter().map(|run| run.rows.clone()).collect();
    let keys: Vec<(f32, Entity)> = blocks.iter().map(|(key, _)| *key).collect();
    let mut blocks: Vec<Option<SpriteRun>> = blocks.into_iter().map(|(_, run)| Some(run)).collect();
    let pieces = pieces(&ranges, sprites, &keys).into_iter();
    let run_of = |piece| match piece {
        Piece::Sprites { run, rows } => Some(SpriteRun {
            pictures: runs[run].pictures.clone(),
            rows,
            block: None,
            shift: SpriteShift::default(),
        }),
        Piece::Block(block) => blocks[block].take(),
    };
    pieces.filter_map(run_of).collect()
}

/// A part of the runs of the sprites, or a block.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Sprites { run: usize, rows: Range<u32> },
    Block(usize),
}

/// The order of the runs of the sprites and of the blocks, each in its own order. A block comes
/// after the sprites that are not in front of it, and splits a run where it has to.
fn pieces(runs: &[Range<u32>], sprites: &[(f32, Entity)], blocks: &[(f32, Entity)]) -> Vec<Piece> {
    let mut all = Vec::with_capacity(runs.len() + blocks.len());
    let mut next = 0;
    for (run, rows) in runs.iter().enumerate() {
        let mut start = rows.start;
        while let Some(key) = blocks.get(next) {
            let ahead = sprites[start as usize..rows.end as usize]
                .partition_point(|sprite| BlendOrder::compare(*sprite, *key) != Ordering::Greater);
            let at = start + ahead as u32;
            if at == rows.end {
                break;
            }
            if at > start {
                all.push(Piece::Sprites {
                    run,
                    rows: start..at,
                });
            }
            all.push(Piece::Block(next));
            next += 1;
            start = at;
        }
        if start < rows.end {
            all.push(Piece::Sprites {
                run,
                rows: start..rows.end,
            });
        }
    }
    all.extend((next..blocks.len()).map(Piece::Block));
    all
}

/// What the blocks of a layer show, by the rule that sprites follow: the picture when its
/// texture is there, white when the picture failed, and nothing while the file is read or its
/// texture is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shows {
    Picture,
    White,
    Nothing,
}

impl Shows {
    pub fn of(is_there: bool, has_failed: bool) -> Self {
        match (is_there, has_failed) {
            (true, _) => Self::Picture,
            (false, true) => Self::White,
            (false, false) => Self::Nothing,
        }
    }
}

#[cfg(test)]
mod tests;
