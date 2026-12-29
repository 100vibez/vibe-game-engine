//! A mesh that is drawn at many places (REQ-RND-158, ADR-0228).
//!
//! Grass, scrub and stones are thousands of equal things. An entity for each of them is work
//! for the CPU in every frame, whether it is drawn or not. [`Places`] is one component with all
//! of them: the mesh of its entity is drawn once at each place.
//!
//! The places are sorted into [tiles](Tile), cubes of a fixed side, and what a frame decides it
//! decides for a tile. Inside a tile they are in the order of their rank, a number that follows
//! from the place alone. A tile that draws fewer draws the first ones, so the same things stay
//! when the camera moves, and on every machine.

use std::ops::Range;
use std::sync::Arc;

use glam::{IVec3, Mat4, Quat, Vec3};

/// The side of a tile when none is named, in metres.
pub const TILE: f32 = 16.0;

/// Where one of the many stands, seen from the entity that has the [`Places`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub position: Vec3,
    pub rotation: Quat,
    /// The same on every axis.
    pub scale: f32,
}

impl Place {
    /// A place without a turn, at the size of the mesh.
    #[must_use]
    pub fn at(position: Vec3) -> Self {
        Self {
            position,
            rotation: Quat::IDENTITY,
            scale: 1.0,
        }
    }

    /// From the mesh to the entity.
    #[must_use]
    pub fn transform(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(Vec3::splat(self.scale), self.rotation, self.position)
    }

    /// The number that orders the places of a tile. It mixes the bits of the place, so two
    /// places that are close have ranks that are far apart.
    fn rank(&self) -> u64 {
        let turn = self.rotation.to_array();
        let numbers = self.position.to_array().into_iter().chain(turn);
        numbers.chain([self.scale]).fold(0_u64, |mixed, number| {
            let mixed = (mixed ^ u64::from(number.to_bits())).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            mixed ^ (mixed >> 29)
        })
    }
}

/// The places of one cube of the grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    /// Its places among [`Places::sorted`].
    pub places: Range<usize>,
    /// The smallest and the largest position.
    pub corners: [Vec3; 2],
    /// The largest scale.
    pub scale: f32,
    /// A number of all its places in their order. A tile with another place has another
    /// number, as surely as two numbers of 64 bits differ.
    pub content: u64,
}

/// The places in the order in which they are drawn.
#[derive(Debug, Default, PartialEq)]
struct Sorted {
    places: Vec<Place>,
    tiles: Vec<Tile>,
}

/// Draws the mesh of its entity once at each place, and not at the entity itself
/// (REQ-RND-158).
///
/// The entity has a [`Mesh`](crate::Mesh) and its `Transform`, and a
/// [`Material`](crate::Material) unless the mesh is a model with materials of its own. The
/// places move with the entity. They are not entities: nothing can be asked of one of them, no
/// ray of the bounced light meets them and no collider stands there.
#[derive(Debug, Clone)]
pub struct Places {
    sorted: Arc<Sorted>,
    /// Up to this distance from the camera every place is drawn, in metres.
    pub near: f32,
    /// From this distance on none is drawn. Between the two, fewer and fewer are.
    pub far: f32,
}
vibe_core::component!(Places);

impl Places {
    /// The places in tiles of [`TILE`], all drawn at any distance.
    #[must_use]
    pub fn new(places: impl IntoIterator<Item = Place>) -> Self {
        Self::in_tiles(places, TILE)
    }

    /// The same in tiles of another side, in metres of the entity.
    ///
    /// # Panics
    ///
    /// When `side` is not above zero.
    #[must_use]
    pub fn in_tiles(places: impl IntoIterator<Item = Place>, side: f32) -> Self {
        assert!(side > 0.0, "a tile has a side above zero");
        let cube = |place: &Place| (place.position / side).floor().as_ivec3();
        let mut places: Vec<(IVec3, u64, Place)> = places
            .into_iter()
            .map(|place| (cube(&place), place.rank(), place))
            .collect();
        places.sort_unstable_by_key(|(cube, rank, _)| (cube.to_array(), *rank));
        let tiles = places
            .chunk_by(|a, b| a.0 == b.0)
            .scan(0, |first, tile| {
                let places = *first..*first + tile.len();
                *first = places.end;
                let positions = || tile.iter().map(|(_, _, place)| place.position);
                let least = positions().reduce(Vec3::min).unwrap_or_default();
                let most = positions().reduce(Vec3::max).unwrap_or_default();
                let scales = tile.iter().map(|(_, _, place)| place.scale.abs());
                let ranks = tile.iter().map(|(_, rank, _)| *rank);
                Some(Tile {
                    places,
                    corners: [least, most],
                    scale: scales.fold(0.0, f32::max),
                    content: ranks.fold(tile.len() as u64, mixed),
                })
            })
            .collect();
        let sorted = Sorted {
            places: places.into_iter().map(|(_, _, place)| place).collect(),
            tiles,
        };
        Self {
            sorted: Arc::new(sorted),
            near: f32::INFINITY,
            far: f32::INFINITY,
        }
    }

    /// Draws all of them up to `near` metres from the camera, and none from `far` on.
    #[must_use]
    pub fn thinned(mut self, near: f32, far: f32) -> Self {
        self.near = near;
        self.far = far.max(near);
        self
    }

    /// How many places there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.sorted.places.len()
    }

    /// Whether there is no place.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sorted.places.is_empty()
    }

    /// The places, tile after tile, and in a tile by rank.
    #[must_use]
    pub fn sorted(&self) -> &[Place] {
        &self.sorted.places
    }

    /// The tiles.
    #[must_use]
    pub fn tiles(&self) -> &[Tile] {
        &self.sorted.tiles
    }

    /// Whether `other` has the same list of places: a copy of this component, and not a list
    /// that was sorted again.
    #[must_use]
    pub fn is_same_list(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.sorted, &other.sorted)
    }
}

/// Mixes a number into another, so that the order of several counts.
#[must_use]
pub fn mixed(into: u64, number: u64) -> u64 {
    let mixed = (into.rotate_left(23) ^ number).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    mixed ^ (mixed >> 29)
}

/// How many of the `places` of a tile are drawn when a `part` of them is.
#[must_use]
pub fn kept(places: usize, part: f32) -> usize {
    ((places as f32 * part.clamp(0.0, 1.0)).ceil() as usize).min(places)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(count: u32) -> Vec<Place> {
        let place = |i: u32| Place::at(Vec3::new(i as f32 * 0.5, 0.0, (i % 7) as f32));
        (0..count).map(place).collect()
    }

    #[test]
    fn req_rnd_158_every_place_is_in_one_tile_of_its_cube() {
        let places = Places::in_tiles(row(200), 8.0);
        let mut seen = 0;
        for tile in places.tiles() {
            let of_tile = &places.sorted()[tile.places.clone()];
            let cube = (of_tile[0].position / 8.0).floor();
            assert!(of_tile.iter().all(|p| (p.position / 8.0).floor() == cube));
            let inside = |p: &Place| {
                p.position.cmpge(tile.corners[0]).all() && p.position.cmple(tile.corners[1]).all()
            };
            assert!(of_tile.iter().all(inside));
            seen += of_tile.len();
        }
        assert_eq!(seen, 200);
        assert!(places.tiles().len() > 1);
    }

    #[test]
    fn req_rnd_158_the_order_does_not_depend_on_the_order_given() {
        let forward = Places::new(row(300));
        let mut turned = row(300);
        turned.reverse();
        let backward = Places::new(turned);
        assert_eq!(forward.sorted(), backward.sorted());
        assert_eq!(forward.tiles(), backward.tiles());
    }

    #[test]
    fn req_rnd_158_a_place_more_leaves_the_order_of_the_others() {
        let few = Places::new(row(100));
        let mut more = row(100);
        more.push(Place::at(Vec3::new(3.3, 0.0, 2.2)));
        let more = Places::new(more);
        let others = more.sorted().iter().copied();
        let others: Vec<Place> = others
            .filter(|place| place.position != Vec3::new(3.3, 0.0, 2.2))
            .collect();
        assert_eq!(few.sorted(), others);
    }

    #[test]
    fn req_rnd_158_the_first_of_a_tile_are_spread_over_it() {
        // A row of 64 along x in one tile: the first 16 by rank are not the 16 at one end.
        let line = (0..64).map(|i| Place::at(Vec3::new(i as f32 * 0.2, 0.0, 0.0)));
        let places = Places::new(line);
        assert_eq!(places.tiles().len(), 1);
        let first: Vec<f32> = places.sorted()[..16].iter().map(|p| p.position.x).collect();
        let reach = first.iter().copied().fold(0.0, f32::max)
            - first.iter().copied().fold(f32::MAX, f32::min);
        assert!(reach > 6.4, "the first 16 span {reach} m of 12.6");
    }

    #[test]
    fn req_rnd_158_a_part_of_a_tile_is_rounded_up() {
        assert_eq!(kept(64, 0.25), 16);
        assert_eq!(kept(64, 0.625), 40);
        assert_eq!(kept(64, 1.0), 64);
        assert_eq!(kept(3, 0.25), 1);
        assert_eq!(kept(0, 1.0), 0);
        assert_eq!(kept(10, 0.0), 0);
    }
}
