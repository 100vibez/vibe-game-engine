//! The rows and the tiles of an entity whose mesh stands at many places (REQ-RND-158).

use std::ops::Range;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use vibe_core::ecs::Entity;
use vibe_renderer::objects::{Bounds, DrawObject, PlacedObject, PlacedTile, SurfaceKind};
use vibe_renderer::places::{kept, mixed, Tile};
use vibe_renderer::{ModelUniformPbr, Places};

use super::new_table::{NewTable, Piece};
use super::{Former, RenderState};
use crate::asset_loading::Stores;
use crate::render::extraction::RenderableEntity;
use crate::render::model::ModelLevels;

/// The places of the entity that is being added to a new table.
pub(super) struct Placing {
    places: Places,
    /// The part of the places of each tile that the table gets.
    kept: f32,
    /// From the entity to the world.
    transform: Mat4,
    /// From the entity to the world in the frame before, if the entity has moved since and
    /// its places are the same: they have moved with it.
    before: Option<Mat4>,
    /// The objects so far, each with the number of its tile.
    objects: Vec<(usize, PlacedObject)>,
    /// The rows so far: what all rows of a block have in common, and the first row that each
    /// tile has in it. Meshes with equal values share a block.
    blocks: Vec<(ModelUniformPbr, Arc<[u32]>)>,
    /// From the origin of the mesh to its farthest part.
    radius: f32,
}

/// Whether the places of an entity are as the table knows them. They are in the table at the
/// place that the entity had, so an entity that moved has other places.
pub(super) fn are_same(known: (Option<&Places>, Mat4), other: (Option<&Places>, Mat4)) -> bool {
    match (known.0, other.0) {
        (Some(a), Some(b)) => {
            a.is_same_list(b) && [a.near, a.far] == [b.near, b.far] && known.1 == other.1
        }
        (None, None) => true,
        _ => false,
    }
}

/// How many of its places a tile has in a table that keeps a part of them.
fn kept_of(tile: &Tile, part: f32) -> usize {
    kept(tile.places.len(), part)
}

/// Everything that a mesh of the radius `reach` draws at the places of a tile, in the world.
fn bounds_of(tile: &Tile, reach: f32, transform: &Mat4) -> Bounds {
    let [least, most] = tile.corners;
    let half_size = (most - least) / 2.0 + Vec3::splat(reach * tile.scale);
    let around = Bounds {
        center: (least + most) / 2.0,
        radius: half_size.length(),
        half_size,
    };
    around.transformed(transform)
}

impl Placing {
    fn new(places: &Places, kept: f32, (before, transform): (Former, Mat4)) -> Self {
        Self {
            places: places.clone(),
            kept,
            transform,
            before: before.moving.then_some(before.transform),
            objects: Vec::new(),
            blocks: Vec::new(),
            radius: 0.0,
        }
    }

    /// The first row of each tile for a mesh whose rows have the values of `template`. Makes
    /// the rows, unless a mesh before had the same values.
    fn rows_of(
        &mut self,
        rows: &mut Vec<ModelUniformPbr>,
        template: &ModelUniformPbr,
    ) -> Arc<[u32]> {
        let same = |block: &&(ModelUniformPbr, Arc<[u32]>)| {
            bytemuck::bytes_of(&block.0) == bytemuck::bytes_of(template)
        };
        if let Some((_, firsts)) = self.blocks.iter().find(same) {
            return Arc::clone(firsts);
        }
        let mut firsts = Vec::new();
        for tile in self.places.tiles() {
            firsts.push(rows.len() as u32);
            let of_tile = &self.places.sorted()[tile.places.clone()];
            rows.extend(of_tile[..kept_of(tile, self.kept)].iter().map(|place| {
                let mut row = *template;
                row.set_transform(self.transform * place.transform());
                let before = self.before.map(|before| before * place.transform());
                row.previous_model = before.map_or(row.model, |before| before.to_cols_array_2d());
                row
            }));
        }
        let firsts: Arc<[u32]> = firsts.into();
        self.blocks.push((*template, Arc::clone(&firsts)));
        firsts
    }

    /// Ends the entity: its tiles and their objects go to the lists of the table.
    pub(super) fn finish(
        self,
        entity: Entity,
        levels: Option<&ModelLevels>,
        (tiles, placed): (&mut Vec<PlacedTile>, &mut Vec<PlacedObject>),
    ) {
        let (sizes, count) = levels.map_or((Arc::from([]), 0), ModelLevels::changes);
        let axes = [
            self.transform.x_axis,
            self.transform.y_axis,
            self.transform.z_axis,
        ];
        let scale = axes.map(|axis| axis.truncate().length());
        let scale = scale.into_iter().fold(0.0, f32::max);
        // Where the entity is, as one number: with it the places are elsewhere in the world.
        let at = self.transform.to_cols_array().map(f32::to_bits);
        let at = at
            .into_iter()
            .fold(0, |at, bits| mixed(at, u64::from(bits)));
        let mut objects = self.objects;
        objects.sort_by_key(|(tile, _)| *tile);
        for of_tile in objects.chunk_by(|a, b| a.0 == b.0) {
            let tile = &self.places.tiles()[of_tile[0].0];
            let first = placed.len();
            placed.extend(of_tile.iter().map(|(_, object)| object.clone()));
            tiles.push(PlacedTile {
                entity,
                bounds: bounds_of(tile, self.radius, &self.transform),
                places: kept_of(tile, self.kept) as u32,
                content: mixed(at, tile.content),
                objects: first..placed.len(),
                radius: self.radius * tile.scale * scale,
                thinned: [self.places.near, self.places.far],
                sizes: Arc::clone(&sizes),
                count,
            });
        }
    }
}

impl RenderState {
    /// Where an entity was in the table before, if it was there, and whether it has carried
    /// its places from there: they move then as it does.
    pub(super) fn before_of(
        &self,
        entity: &RenderableEntity,
        former: Option<&Former>,
    ) -> (Former, bool) {
        let mut before = former.copied().unwrap_or(Former {
            transform: entity.transform,
            moving: false,
        });
        let carried = entity.places.is_some() && self.has_carried(entity, &before);
        if entity.places.is_some() {
            // A list that is new begins without motion, also on what moved without one.
            before.moving = carried;
        }
        (before, carried)
    }

    /// Whether the places of an entity have moved with it since the table before: it has
    /// them as the table knows them, the same part of them is kept, and it is elsewhere.
    /// Places that are others, or the places of an entity that is new, begin without motion.
    fn has_carried(&self, entity: &RenderableEntity, before: &Former) -> bool {
        let mut known = self.known.entities.iter();
        let known = known.find(|known| known.entity == entity.entity);
        let same = known
            .zip(entity.places.as_ref())
            .is_some_and(|(known, now)| {
                let before = known.places.as_ref();
                before.is_some_and(|before| before.is_same_list(now))
            });
        let kept = self.settings.config.places.kept;
        same && self.known.kept_places == Some(kept) && before.transform != entity.transform
    }

    /// Adds what is drawn of an entity: its mesh where the entity is, or at each of its
    /// places. Returns the rows that move with the entity.
    pub(super) fn add_drawn(
        &mut self,
        new: &mut NewTable,
        places: (Former, Mat4),
        entity: &RenderableEntity,
        stores: Stores<'_>,
    ) -> Vec<(u32, Range<usize>)> {
        // With no part kept the entity has no rows and no tiles, and is no single object.
        let kept = self.settings.config.places.kept;
        let many = entity.places.as_ref();
        new.placing = many.map(|many| Placing::new(many, kept, places));
        let rows = self.add_entity(new, places, entity, stores);
        match entity.places {
            Some(_) => Vec::new(),
            None => rows,
        }
    }

    /// Adds a mesh of the entity that stands at many places: a row for each place, unless
    /// another of its meshes has the same, and an object for each tile. A mesh that is blended
    /// with what is behind it is not drawn: it would have to be sorted place by place.
    pub(super) fn add_placed_piece(
        &mut self,
        new: &mut NewTable,
        transform: Mat4,
        piece: &Piece<'_>,
        stores: Stores<'_>,
    ) {
        if piece.kind == SurfaceKind::Transparent {
            return;
        }
        let still = Former {
            transform,
            moving: false,
        };
        let (template, material) = self.row_and_textures((still, transform), piece, stores);
        self.known.coated |= template.has_coat();
        self.known.thin |= template.is_thin();
        let hides_repeats = self.hides_repeats(piece);
        let levels = new.in_levels(piece);
        let Some(placing) = new.placing.as_mut() else {
            return;
        };
        let firsts = placing.rows_of(&mut new.rows, &template);
        placing.radius = placing.radius.max(piece.mesh.radius());
        let second = piece.mesh.second_coordinates.as_ref();
        let second = second.map(|second| Arc::clone(&second.buffer));
        let tiles = placing.places.tiles().iter().enumerate();
        for (number, tile) in tiles.filter(|(_, tile)| kept_of(tile, placing.kept) > 0) {
            let reach = piece.mesh.radius();
            let chunks = piece.mesh.chunks.iter();
            placing.objects.extend(chunks.map(|chunk| {
                let object = DrawObject {
                    entity: piece.entity,
                    vertex_buffer: Arc::clone(&piece.mesh.vertex_buffer),
                    second_coordinates: second.clone(),
                    index_buffer: Arc::clone(&piece.mesh.index_buffer),
                    indices: chunk.indices.clone(),
                    material: material.clone(),
                    kind: piece.kind,
                    double_sided: piece.double_sided,
                    seen: piece.is_seen(),
                    cast_shadows: piece.casts_shadows(),
                    hides_repeats,
                    row: firsts[number],
                    local: chunk.bounds,
                    bounds: bounds_of(tile, reach, &placing.transform),
                    moving: placing.before.is_some(),
                    in_levels: None,
                };
                let levels = levels.clone();
                (number, PlacedObject { object, levels })
            }));
        }
    }
}
