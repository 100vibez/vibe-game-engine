//! Which pieces of the ground are drawn for an eye, and at which spacing.

use glam::Vec2;

use super::tiles::{TerrainTiles, TileOnGpu};

/// The part of a ring, at its far side, in which every second post moves onto the line
/// between its neighbours.
pub const MORPH_PART: f32 = 0.15;

/// The nearest ring must be this many sides of a piece wide, so that a piece is the shape
/// of the next ring wherever it meets it: the diagonal of a piece, over the part of the
/// ring that is left when the morph is taken from both of its ends.
const LEAST_REACH: f32 = std::f32::consts::SQRT_2 / (1.0 - 2.0 * MORPH_PART) + 0.01;

/// How finely the ground is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detail {
    /// Cells along one side of a piece: a power of two, at most 128 and half a tile.
    pub grid: u32,
    /// How far the finest posts reach from the eye, in sides of a piece of the finest
    /// posts. Each ring after it reaches twice as far. Never less than about 2.03.
    pub reach: f32,
}

impl Detail {
    /// The detail of a quality tier (REQ-RND-162): 16, 32 and 64 cells along a piece with
    /// the least reach, and at the highest tier 64 cells whose finest posts reach half as
    /// far again.
    #[must_use]
    pub fn of(tier: crate::QualityTier) -> Self {
        let (grid, reach) = match tier {
            crate::QualityTier::Low => (16, 0.0),
            crate::QualityTier::Medium => (32, 0.0),
            crate::QualityTier::High => (64, 0.0),
            crate::QualityTier::Ultra => (64, 3.0),
        };
        Self { grid, reach }
    }

    /// The cells of a piece and the reach as they are used on a terrain: a piece is never
    /// wider than half a tile, so that it reads one tile.
    pub(super) fn used(self, tiles: &TerrainTiles) -> (i32, f32) {
        let most = (tiles.tile_cells / 2).max(2);
        let grid = self.grid.next_power_of_two().clamp(2, most.min(128)) as i32;
        (grid, self.reach.max(LEAST_REACH))
    }
}

/// One square piece of the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// Its corner of lowest x and z, in posts of the finest level.
    pub post: [i32; 2],
    /// The spacing of its own posts: 2 to this power, in posts of the finest level.
    pub ring: u32,
    /// Whether it is a quarter of a piece of its ring, drawn with half as many cells along
    /// a side: where the ring inside it begins in the other quarters, or has no heights.
    pub quarter: bool,
    /// The level of the tile whose heights it reads.
    pub level: u32,
    /// That tile, by its column and row in its level.
    pub tile: [i32; 2],
    /// That tile on the GPU.
    pub on_gpu: TileOnGpu,
    /// For its sides of lowest x, of highest x, of lowest z and of highest z: by how many
    /// levels the piece beyond the side is wider, where the posts of its own level end
    /// there, and 0 where they go on or the ground ends. The piece beyond is of the finest
    /// level that has a tile there, which can be more than one level wider. Along such a
    /// side its corners lie on the posts of that level only, which are the corners of the
    /// piece beyond it: heights that are rounded to whole codes do not lie on the line
    /// between two wider posts to the last bit, and the border would have a gap.
    ///
    /// A corner is not moved out of its tile, so the number is at most that of the levels
    /// whose spacing fits in a side of a tile: one for tiles of 4 cells, two from 16 cells,
    /// three from 64 cells. A level that ends against one further apart than that keeps a
    /// gap at that border.
    pub ends: [u8; 4],
}

impl Piece {
    /// Cells along one of its sides, for pieces of `grid` cells.
    #[must_use]
    pub fn cells(&self, grid: u32) -> u32 {
        if self.quarter {
            grid / 2
        } else {
            grid
        }
    }

    /// The four quarters of a whole piece of `grid` cells, which have its corners at the same
    /// places. What lies beyond a side of the piece lies beyond that side of its quarters.
    pub(super) fn quarters(&self, grid: u32) -> [Self; 4] {
        let half = (grid as i32 / 2) << self.ring;
        [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[x, z]| {
            let [low_x, high_x, low_z, high_z] = self.ends;
            let of = |at: i32, [low, high]: [u8; 2]| if at == 0 { [low, 0] } else { [0, high] };
            let ([low_x, high_x], [low_z, high_z]) =
                (of(x, [low_x, high_x]), of(z, [low_z, high_z]));
            Self {
                post: [self.post[0] + x * half, self.post[1] + z * half],
                quarter: true,
                ends: [low_x, high_x, low_z, high_z],
                ..*self
            }
        })
    }
}

/// How far a post of a ring is moved onto the line between its neighbours, from 0 to 1, at
/// a distance on the plan from the eye. The shader of the ground does the same.
#[must_use]
pub fn morph(tiles: &TerrainTiles, detail: Detail, ring: u32, distance: f32) -> f32 {
    let far = reach_of(tiles, detail, ring);
    ((distance - far * (1.0 - MORPH_PART)) / (far * MORPH_PART)).clamp(0.0, 1.0)
}

/// Where a corner of a piece is drawn: x, y, z in the world. `index` counts the corners of
/// the piece along x and z, and `height` gives the height in metres of a post of a tile,
/// by the level, the tile and the post's column and row in it. The shader of the ground
/// does the same arithmetic.
pub fn corner(
    tiles: &TerrainTiles,
    detail: Detail,
    piece: &Piece,
    index: [u32; 2],
    eye: [f32; 2],
    height: impl Fn(u32, [i32; 2], [u32; 2]) -> f32,
) -> [f32; 3] {
    let step = 1_i32 << piece.ring;
    let own = [0, 1].map(|axis| piece.post[axis] + index[axis] as i32 * step);
    // Every second post of the ring, counted from the origin of the terrain, moves onto
    // the post before it.
    let mut onto = own.map(|post| post - (post.div_euclid(step) & 1) * step);
    // On a side where the level ends: onto the post before it of the level beyond the side.
    let cells = piece.cells(detail.used(tiles).0 as u32);
    let wider = |low: usize, at: u32| match at {
        0 => piece.ends[low],
        at if at == cells => piece.ends[low + 1],
        _ => 0,
    };
    let wider = [wider(0, index[0]), wider(2, index[1])];
    let is_end = wider != [0, 0];
    if is_end {
        // A side across x has its x on a line of tiles; the corner moves along the side.
        let along = |axis: usize, levels: u8| {
            let beyond = 1_i32 << (2 * (piece.level + u32::from(levels)));
            own[axis] - own[axis].rem_euclid(beyond)
        };
        onto = [along(0, wider[1]), along(1, wider[0])];
    }
    let read = |post: [i32; 2]| {
        let size = tiles.tile_posts(piece.level as usize);
        let stride = 1_i32 << (2 * piece.level);
        let inside = [0, 1].map(|axis| ((post[axis] - piece.tile[axis] * size) / stride) as u32);
        height(piece.level, piece.tile, inside)
    };
    let (from, to) = (Vec2::from(tiles.place(own)), Vec2::from(tiles.place(onto)));
    let part = morph(tiles, detail, piece.ring, from.distance(Vec2::from(eye)));
    let part = if is_end { 1.0 } else { part };
    // At both ends the place is that of a post to the last bit, as in the shader.
    if part <= 0.0 {
        return [from.x, read(own), from.y];
    }
    if part >= 1.0 {
        return [to.x, read(onto), to.y];
    }
    let on_plan = from.lerp(to, part);
    let up = read(own) + (read(onto) - read(own)) * part;
    [on_plan.x, up, on_plan.y]
}

/// How far a ring reaches from the eye, in metres on the plan.
fn reach_of(tiles: &TerrainTiles, detail: Detail, ring: u32) -> f32 {
    let (grid, reach) = detail.used(tiles);
    reach * grid as f32 * tiles.spacing * (1_u32 << ring) as f32
}

/// The ring for a view that is not the eye's and shows `metres` of ground from its middle
/// to its side: the finest ring of which eight pieces in a row cover the view.
#[must_use]
pub fn ring_across(tiles: &TerrainTiles, detail: Detail, metres: f32) -> u32 {
    let side = detail.used(tiles).0 as f32 * tiles.spacing;
    (metres / (4.0 * side)).max(1.0).log2().ceil() as u32
}

/// What is the same for the whole walk.
struct Walk<'a, F> {
    tiles: &'a TerrainTiles,
    detail: Detail,
    eye: Vec2,
    /// `Some`: every piece has this ring, whatever its distance from the eye.
    fixed: Option<u32>,
    seen: F,
    pieces: Vec<Piece>,
}

/// The pieces to draw for an eye at `eye` (x and z in the world). `seen` says whether a
/// box of the world, from its lowest to its highest corner as x, y, z, can be seen at all.
pub fn pieces(
    tiles: &TerrainTiles,
    detail: Detail,
    eye: [f32; 2],
    seen: impl Fn([f32; 3], [f32; 3]) -> bool,
) -> Vec<Piece> {
    walk(tiles, detail, (eye, None), seen)
}

/// The pieces of one ring that cover what `seen` lets through, for a view that is not the
/// eye's, as a map of shadows is. Where the ground has no posts as fine as the ring, the
/// pieces have the finest that it has there.
pub fn pieces_of_ring(
    tiles: &TerrainTiles,
    detail: Detail,
    ring: u32,
    seen: impl Fn([f32; 3], [f32; 3]) -> bool,
) -> Vec<Piece> {
    walk(tiles, detail, ([0.0; 2], Some(ring)), seen)
}

fn walk(
    tiles: &TerrainTiles,
    detail: Detail,
    (eye, fixed): ([f32; 2], Option<u32>),
    seen: impl Fn([f32; 3], [f32; 3]) -> bool,
) -> Vec<Piece> {
    let Some(top) = tiles.levels.len().checked_sub(1) else {
        return Vec::new();
    };
    let (grid, _) = detail.used(tiles);
    // A whole tile of the coarsest level is one piece of the widest ring.
    let ring = (tiles.tile_cells as i32 / grid).max(1).ilog2() + 2 * top as u32;
    let size = tiles.tile_posts(top);
    let mut walk = Walk {
        tiles,
        detail,
        eye: Vec2::from(eye),
        fixed,
        seen,
        pieces: Vec::new(),
    };
    for tile in tiles.levels[top].keys() {
        walk.visit([tile[0] * size, tile[1] * size], ring);
    }
    walk.pieces
}

impl<F: Fn([f32; 3], [f32; 3]) -> bool> Walk<'_, F> {
    /// The side of a piece of a ring, in posts of the finest level.
    fn side(&self, ring: u32) -> i32 {
        self.detail.used(self.tiles).0 << ring
    }

    /// The tile that a piece of a ring at a place reads, if the terrain has it.
    fn source(&self, post: [i32; 2], ring: u32) -> Option<(u32, [i32; 2], TileOnGpu)> {
        let top = self.tiles.levels.len() as u32 - 1;
        let level = (ring / 2).min(top);
        let (tile, on_gpu) = self.tiles.tile_at(level as usize, post)?;
        Some((level, tile, on_gpu))
    }

    /// Whether the square of `side` posts at `post` comes nearer to the eye than `reach`.
    fn within(&self, post: [i32; 2], side: i32, reach: f32) -> bool {
        let low = Vec2::from(self.tiles.place(post));
        let high = Vec2::from(self.tiles.place([post[0] + side, post[1] + side]));
        let nearest = self.eye.clamp(low, high);
        nearest.distance_squared(self.eye) < reach * reach
    }

    /// Whether the square of `side` posts at `post` is drawn with the ring `inner` or a
    /// finer one, and not with the ring before it.
    fn goes_in(&self, post: [i32; 2], side: i32, inner: u32) -> bool {
        match self.fixed {
            Some(ring) => inner >= ring,
            None => self.within(post, side, reach_of(self.tiles, self.detail, inner)),
        }
    }

    /// Draws the piece of a ring at `post`, or the pieces of the rings inside it.
    fn visit(&mut self, post: [i32; 2], ring: u32) {
        let side = self.side(ring);
        let Some(source) = self.source(post, ring) else {
            return;
        };
        if !self.is_seen(post, side, source.2) {
            return;
        }
        let inner = ring.checked_sub(1);
        let inner = inner.filter(|inner| self.goes_in(post, side, *inner));
        let Some(inner) = inner else {
            self.push(post, ring, false, source);
            return;
        };
        let half = side / 2;
        for quarter in [[0, 0], [half, 0], [0, half], [half, half]] {
            let at = [post[0] + quarter[0], post[1] + quarter[1]];
            if self.source(at, inner).is_some() && self.goes_in(at, half, inner) {
                self.visit(at, inner);
            } else if self.is_seen(at, half, source.2) {
                self.push(at, ring, true, source);
            }
        }
    }

    fn is_seen(&self, post: [i32; 2], side: i32, tile: TileOnGpu) -> bool {
        let low = self.tiles.place(post);
        let high = self.tiles.place([post[0] + side, post[1] + side]);
        (self.seen)([low[0], tile.low, low[1]], [high[0], tile.high, high[1]])
    }

    fn push(
        &mut self,
        post: [i32; 2],
        ring: u32,
        quarter: bool,
        (level, tile, on_gpu): (u32, [i32; 2], TileOnGpu),
    ) {
        let side = self.side(ring) / if quarter { 2 } else { 1 };
        // One post beyond the middle of each side.
        let ([x, z], half) = (post, side / 2);
        let beyond = [
            [x - 1, z + half],
            [x + side, z + half],
            [x + half, z - 1],
            [x + half, z + side],
        ];
        let ends = beyond.map(|post| self.wider_at(level as usize, post));
        self.pieces.push(Piece {
            post,
            ring,
            quarter,
            level,
            tile,
            on_gpu,
            ends,
        });
    }

    /// By how many levels the ground at a post is wider than a level: 0 where that level
    /// has a tile there, and where no wider level has one, which is where the ground ends.
    /// No more than the levels whose spacing fits in a side of a tile ([`Piece::ends`]).
    fn wider_at(&self, level: usize, post: [i32; 2]) -> u8 {
        let has = |level: &usize| self.tiles.tile_at(*level, post).is_some();
        if has(&level) {
            return 0;
        }
        let Some(found) = (level + 1..self.tiles.levels.len()).find(has) else {
            return 0;
        };
        let most = self.tiles.tile_cells.max(1).ilog2() / 2;
        (found - level).min(most as usize) as u8
    }
}
