//! Meshes that stand at many places, tile by tile (REQ-RND-158, ADR-0228).
//!
//! A tile is in the table as a few objects, one for each part of its mesh, and each of them
//! draws one row for every place of the tile. So a frame walks the tiles and not the places:
//! it asks once for each tile whether a view sees it, how many of its places the view draws and
//! at which level of detail. The first places of a tile are drawn, in the order that
//! [`Places`](crate::Places) gave them.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use vibe_core::ecs::Entity;

use super::changes::holes_of;
use super::levels::{level_at, level_on_sun_map, WAY_BACK};
use super::object::BatchKey;
use super::{Bounds, DrawObject, InLevels, ObjectTable, SurfaceKind, Viewer};
use crate::places::kept;
use crate::slots::{MeshLevels, PlacesDrawn};

/// A part of a mesh at the places of one tile.
#[derive(Clone)]
pub struct PlacedObject {
    /// How it is drawn. Its row is the one of the first place, the rows of the others follow
    /// it, and its bounds are those of the tile.
    pub object: DrawObject,
    /// The levels of detail that it is a part of, if the mesh has any.
    pub levels: Option<InLevels>,
}

/// The places of an entity in one tile.
#[derive(Debug, Clone)]
pub struct PlacedTile {
    /// The entity that has the places.
    pub entity: Entity,
    /// Everything that stands in the tile, in the world.
    pub bounds: Bounds,
    /// How many places it has. Each of its objects has as many rows.
    pub places: u32,
    /// A number of where each of them is in the world: of the places and of the entity that
    /// has them. Another place gives another number, as surely as two numbers of 64 bits
    /// differ.
    pub content: u64,
    /// Its objects in the list that [`ObjectTable::set_placed`] got.
    pub objects: Range<usize>,
    /// The radius of the ball around the largest of them, in the world.
    pub radius: f32,
    /// Up to this distance from a view all of them are drawn, and from the second on none, in
    /// metres of the world.
    pub thinned: [f32; 2],
    /// The sizes at which the levels of detail of the mesh change, as in
    /// [`Leveled`](super::Leveled). Empty for a mesh without levels.
    pub sizes: Arc<[f32]>,
    /// How many levels have a mesh.
    pub count: usize,
}

/// What a view draws of a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Drawn {
    /// The level of detail, or `None` for the finest that has a mesh.
    pub level: Option<usize>,
    /// How many of its places, the first ones.
    pub places: u32,
}

/// What tells a tile from another one, for the maps that are kept: everything that its shadow
/// and its picture in a probe depend on. Numbers are compared by their bits.
#[derive(PartialEq, Eq, Hash)]
struct Look {
    entity: Entity,
    /// The middle and the radius of its bounds.
    place: [u32; 4],
    /// How many stand there, and the number of where they stand.
    places: (u32, u64),
    /// The distances between which fewer and fewer are drawn.
    thinned: [u32; 2],
    /// What is drawn of each, and where it has holes if it is masked.
    drawn: Vec<(Drawing, Option<[u32; 6]>)>,
    /// Whether it moves with its entity: the maps that are kept do not have it then.
    moving: bool,
    /// Which of its parts cast a shadow (REQ-RND-157).
    casts: Vec<bool>,
}

impl Look {
    fn caster(&self) -> Option<Entity> {
        self.casts.contains(&true).then_some(self.entity)
    }
}

/// What a view shows of a tile and no map of shadows has: of each part whether it is seen, its
/// colour and its glow.
#[derive(PartialEq, Eq)]
struct Face(Vec<(bool, [u32; 8])>);

/// A tile as the table before had it.
struct Known {
    look: Look,
    face: Face,
    bounds: Bounds,
}

/// A [`BatchKey`] as numbers: which buffers and which material, by where they are in memory.
type Drawing = ([usize; 3], Range<u32>, SurfaceKind, [bool; 2]);

fn drawing((vertices, indices, range, material, kind, flags): BatchKey) -> Drawing {
    let at = [vertices.addr(), indices.addr(), material.addr()];
    (at, range, kind, flags)
}

/// All tiles of the table.
#[derive(Default)]
pub(super) struct Placed {
    pub tiles: Vec<PlacedTile>,
    pub objects: Vec<PlacedObject>,
    /// The batch of each object.
    pub batches: Vec<u32>,
    /// What the camera draws of each tile. Parallel to `tiles`.
    camera: Vec<Drawn>,
    /// The most rows that one view names of all tiles together.
    pub rows: u64,
    settings: PlacesDrawn,
    /// The tiles of the table before.
    before: Vec<Known>,
    /// The objects of the table before. While they are here, nothing new is in memory where
    /// their buffers are, so a look that is equal is the same mesh.
    held: Vec<PlacedObject>,
    /// The level of detail that the camera drew of each tile of the table before.
    chosen: HashMap<(Entity, [u32; 4]), Chosen>,
}

/// The level that the camera drew of a tile, and the sizes at which its levels change.
type Chosen = (Arc<[f32]>, Option<usize>);

/// The middle and the radius of the bounds of a tile, as bits.
fn place_of(bounds: &Bounds) -> [u32; 4] {
    bounds
        .center
        .extend(bounds.radius)
        .to_array()
        .map(f32::to_bits)
}

impl PlacedTile {
    /// The most rows that one view names of the tile: one for each of its places and each of
    /// its objects that are drawn together. A view draws one level of detail of a tile, so of
    /// the objects of several levels only those of the largest level count. `objects` is the
    /// list that [`Self::objects`] is a part of.
    #[must_use]
    pub fn listed(&self, objects: &[PlacedObject]) -> u64 {
        let objects = &objects[self.objects.clone()];
        let at = |level: usize| {
            let is_drawn = |placed: &&PlacedObject| {
                let part = placed.levels.as_ref();
                part.is_none_or(|part| part.levels.contains(&level))
            };
            objects.iter().filter(is_drawn).count()
        };
        let most = (0..=self.sizes.len()).map(at).max().unwrap_or(0);
        u64::from(self.places) * most as u64
    }

    /// How many of the places a view draws that is `distance` metres away.
    fn places_at(&self, distance: f32, settings: PlacesDrawn) -> u32 {
        if settings.reach <= 0.0 {
            return 0;
        }
        let [near, far] = self.thinned.map(|at| at * settings.reach);
        let part = if distance <= near {
            1.0
        } else if distance >= far {
            0.0
        } else {
            (far - distance) / (far - near)
        };
        kept(self.places as usize, part) as u32
    }

    /// What a view draws that chooses for itself: a lamp or a probe from its place, a map of
    /// the sun from what it shows. `nearer` multiplies the sizes at which the levels of detail
    /// change, if they are chosen by size.
    fn drawn_by(&self, viewer: Viewer, settings: PlacesDrawn, nearer: Option<f32>) -> Drawn {
        match viewer {
            Viewer::Camera | Viewer::Shown => Drawn {
                level: None,
                places: self.places,
            },
            Viewer::Place { eye, focal } => {
                let distance = self.bounds.box_distance(eye);
                let size = self.size_at(distance, focal);
                Drawn {
                    level: nearer.map(|nearer| level_at(size, &self.sizes, nearer)),
                    places: self.places_at(distance, settings),
                }
            }
            Viewer::SunMap {
                middle,
                reach,
                texel,
            } => {
                // What a camera in the middle of the map draws. The maps are made around the
                // camera, so a place that it draws has its shadow, and the choice follows
                // from the map alone: one that is kept shows what a new one would. A thing
                // smaller than a texel has no shadow.
                let shown = settings.sun_shadows && self.radius * 2.0 >= texel;
                let levels = (&*self.sizes, self.count);
                let on_map = |nearer| level_on_sun_map(self.radius, (reach, texel), levels, nearer);
                let distance = self.bounds.box_distance(middle);
                Drawn {
                    level: nearer.map(on_map),
                    places: if shown {
                        self.places_at(distance, settings)
                    } else {
                        0
                    },
                }
            }
        }
    }

    /// How large one of the things is on a picture that is `distance` metres away, as a part
    /// of its height.
    fn size_at(&self, distance: f32, focal: f32) -> f32 {
        if distance <= 0.0 {
            return f32::INFINITY;
        }
        self.radius * focal / distance
    }
}

impl ObjectTable {
    /// Says which meshes of a table that [`Self::replace`] has made stand at many places. The
    /// rows of every tile are in the table already.
    pub fn set_placed(&mut self, tiles: Vec<PlacedTile>, objects: Vec<PlacedObject>) {
        let own = self.objects.len() as u32;
        let key = |index: &u32| self.objects[*index as usize].batch_key();
        let known = (0..).zip(&self.batch_objects);
        let mut numbers: HashMap<BatchKey, u32> =
            known.map(|(batch, index)| (key(index), batch)).collect();
        let mut firsts = Vec::new();
        let batches = (0..).zip(&objects).map(|(index, placed): (u32, _)| {
            let next = (self.batch_objects.len() + firsts.len()) as u32;
            *numbers.entry(placed.object.batch_key()).or_insert_with(|| {
                firsts.push(own + index);
                next
            })
        });
        let batches: Vec<u32> = batches.collect();
        self.batch_objects.extend(firsts);
        // A tile that stands where it stood goes on with the level that the camera drew of
        // it, unless it has another model now: the finer level comes back as late as before.
        let chosen = std::mem::take(&mut self.placed.chosen);
        let all = |tile: &PlacedTile| {
            let before = chosen.get(&(tile.entity, place_of(&tile.bounds)));
            let same = before.filter(|(sizes, _)| **sizes == *tile.sizes);
            Drawn {
                level: same.and_then(|(_, level)| *level),
                places: tile.places,
            }
        };
        let before = std::mem::take(&mut self.placed.before);
        let held = std::mem::take(&mut self.placed.held);
        self.placed = Placed {
            camera: tiles.iter().map(all).collect(),
            rows: tiles.iter().map(|tile| tile.listed(&objects)).sum(),
            settings: self.placed.settings,
            batches,
            tiles,
            objects,
            before: Vec::new(),
            held: Vec::new(),
            chosen: HashMap::new(),
        };
        self.note_other_tiles(&before);
        drop(held);
    }

    /// Forgets the tiles, and keeps what the maps that are kept have of them.
    pub(super) fn end_placed(&mut self) {
        let before = self.known_tiles();
        let tiles = self.placed.tiles.iter().zip(&self.placed.camera);
        let chosen = tiles.map(|(tile, drawn)| {
            let at = (tile.entity, place_of(&tile.bounds));
            (at, (tile.sizes.clone(), drawn.level))
        });
        self.placed = Placed {
            settings: self.placed.settings,
            chosen: chosen.collect(),
            before,
            held: std::mem::take(&mut self.placed.objects),
            ..Default::default()
        };
        // The batches of the tiles go with them.
        let own = self.objects.len() as u32;
        self.batch_objects.retain(|index| *index < own);
    }

    /// What a view shows of the parts of a tile.
    fn face_of(&self, objects: &[PlacedObject]) -> Face {
        let face = |PlacedObject { object, .. }: &PlacedObject| {
            let row = &self.rows[object.row as usize];
            let [red, green, blue, alpha] = row.base_color;
            let [r, g, b, _] = row.emissive_color;
            let strength = row.metallic_roughness[2];
            let light = [red, green, blue, alpha, r, g, b, strength];
            (object.seen, light.map(f32::to_bits))
        };
        Face(objects.iter().map(face).collect())
    }

    fn known_tiles(&self) -> Vec<Known> {
        let look = |tile: &PlacedTile| {
            let objects = &self.placed.objects[tile.objects.clone()];
            let drawn = objects.iter().map(|placed| {
                let holes = holes_of(&placed.object, &self.rows);
                (drawing(placed.object.batch_key()), holes)
            });
            let look = Look {
                entity: tile.entity,
                place: place_of(&tile.bounds),
                places: (tile.places, tile.content),
                thinned: tile.thinned.map(f32::to_bits),
                drawn: drawn.collect(),
                moving: objects.iter().any(|placed| placed.object.moving),
                casts: objects.iter().map(|o| o.object.is_caster()).collect(),
            };
            Known {
                look,
                face: self.face_of(objects),
                bounds: tile.bounds,
            }
        };
        self.placed.tiles.iter().map(look).collect()
    }

    /// Notes the tiles that are not as before as changes, for the maps that are kept.
    fn note_other_tiles(&mut self, before: &[Known]) {
        let now = self.known_tiles();
        let old: HashMap<&Look, &Face> = before.iter().map(|b| (&b.look, &b.face)).collect();
        let new: HashSet<&Look> = now.iter().map(|known| &known.look).collect();
        let gone = before.iter().filter(|known| !new.contains(&known.look));
        let come = now.iter().filter(|known| !old.contains_key(&known.look));
        for known in gone.chain(come) {
            self.note_tile(known.bounds, known.look.caster(), known.look.moving);
        }
        // What only looks different goes on casting its shadow: no map of the sun is drawn
        // again for it (REQ-RND-157), while a probe that shows it is.
        for Known { look, face, bounds } in &now {
            if old.get(look).is_some_and(|old| *old != face) {
                self.surfaces_changed = true;
                self.note_tile(*bounds, None, look.moving);
            }
        }
    }

    /// Notes that a tile is another one. `caster` is its entity, if it casts a shadow.
    fn note_tile(&mut self, bounds: Bounds, caster: Option<Entity>, moving: bool) {
        self.changes.push(bounds);
        self.changed_entities.push(caster);
        if !moving {
            self.still_changes.push(bounds);
            let casts = caster.map(|_| bounds);
            self.still_casters.changes.extend(casts);
        }
    }

    /// Whether something moves where `sees` looks: an object, or the places of an entity
    /// that moves.
    pub fn any_moves(&self, sees: impl Fn(&DrawObject) -> bool) -> bool {
        let moves = |object: &DrawObject| object.moving && sees(object);
        let placed = self.placed.objects.iter().map(|placed| &placed.object);
        self.objects.iter().chain(placed).any(moves)
    }

    /// Chooses what the camera of a frame draws of each tile: how many of its places, by the
    /// distance, and the level of detail of all of them, by the size of one of them where the
    /// tile is nearest. A finer level comes back a little later than it went.
    pub fn choose_places(&mut self, (projection, eye): (&Mat4, Vec3), settings: PlacesDrawn) {
        if settings != std::mem::replace(&mut self.placed.settings, settings) {
            self.note_all_tiles();
        }
        let is_flat = projection.w_axis.w != 0.0;
        let focal = projection.y_axis.y.abs();
        let levels = self.levels.settings();
        for (tile, drawn) in self.placed.tiles.iter().zip(&mut self.placed.camera) {
            let distance = tile.bounds.box_distance(eye);
            let size = if is_flat {
                tile.radius * focal
            } else {
                tile.size_at(distance, focal)
            };
            let level = match levels {
                MeshLevels::BySize(by_size) if !tile.sizes.is_empty() => {
                    let level = level_at(size, &tile.sizes, by_size.nearer);
                    let back = level_at(size, &tile.sizes, by_size.nearer * WAY_BACK);
                    Some(match drawn.level {
                        Some(old) if level < old => back.min(old),
                        _ => level,
                    })
                }
                _ => None,
            };
            let places = if is_flat {
                tile.places
            } else {
                tile.places_at(distance, settings)
            };
            *drawn = Drawn { level, places };
        }
    }

    /// With other settings every map that is kept shows other places, or other levels of
    /// detail of them.
    pub(super) fn note_all_tiles(&mut self) {
        for tile in 0..self.placed.tiles.len() {
            let of = &self.placed.tiles[tile];
            let objects = &self.placed.objects[of.objects.clone()];
            let casts = objects.iter().any(|placed| placed.object.is_caster());
            let (bounds, caster) = (of.bounds, casts.then_some(of.entity));
            self.note_tile(bounds, caster, false);
        }
    }

    /// What a view draws of a tile.
    pub(super) fn drawn_of(&self, tile: usize, viewer: Viewer) -> Drawn {
        let of = &self.placed.tiles[tile];
        let nearer = match self.levels.settings() {
            MeshLevels::BySize(by_size) if !of.sizes.is_empty() => Some(by_size.nearer),
            _ => None,
        };
        match viewer {
            Viewer::Camera | Viewer::Shown => self.placed.camera[tile],
            _ => of.drawn_by(viewer, self.placed.settings, nearer),
        }
    }

    /// Whether a view that draws `level` of a tile draws this object of it.
    pub(super) fn is_at_level(&self, placed: &PlacedObject, level: Option<usize>) -> bool {
        let part = placed.levels.as_ref();
        part.is_none_or(|part| self.levels.has(part, level))
    }

    /// The object that a batch is drawn as: one of the table, or one of a tile.
    pub(super) fn drawn(&self, index: u32) -> &DrawObject {
        let own = self.objects.len();
        match self.objects.get(index as usize) {
            Some(object) => object,
            None => &self.placed.objects[index as usize - own].object,
        }
    }

    /// How many rows the table has: one for each material of an object, and for each place of
    /// a mesh that stands at many.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    /// How many tiles the table has, and how many places in all of them.
    #[must_use]
    pub fn placed(&self) -> (usize, u32) {
        let places = self.placed.tiles.iter().map(|tile| tile.places).sum();
        (self.placed.tiles.len(), places)
    }
}

#[cfg(test)]
mod tests;
