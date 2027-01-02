//! The header of a terrain: `terrain.json` in its folder.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::Deserialize;

use super::TerrainError;

/// Each level has this many times the spacing of the level below it, and a tile covers
/// this many tiles of the level below it along each side.
pub const STEP: i32 = 4;

/// A post of a terrain lies at most this many posts of the finest level from the origin,
/// along x and along z: 2 to the power of 24. Further out a number of 32 bits with a point
/// does not tell two neighbouring posts apart, and the posts are counted in whole numbers
/// of 32 bits, with room for the sums that are made with them.
pub const FURTHEST_POST: i64 = 1 << 24;

/// The longest length that a terrain can have, in metres, and the shortest is one divided by
/// it: a number of 32 bits holds the square of each, which what draws and what collides make
/// of them.
const LONGEST: f64 = 1e18;

/// One tile of one level: the level, counted from the finest, and the tile's column and row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileAt {
    /// The level, counted from the finest.
    pub level: usize,
    /// The column of the tile (along x) and its row (along z), counted from the origin.
    pub tile: [i32; 2],
}

impl TileAt {
    /// The tile of the next level that covers this one.
    #[must_use]
    pub fn coarser(self) -> Self {
        let [i, j] = self.tile;
        Self {
            level: self.level + 1,
            tile: [i.div_euclid(STEP), j.div_euclid(STEP)],
        }
    }
}

/// One level of a terrain: its spacing and the tiles that it has.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainLevel {
    /// The distance between two posts, in metres.
    pub spacing: f64,
    /// The tiles that the level has, each by column and row.
    pub tiles: BTreeSet<[i32; 2]>,
}

/// One material of the ground, in the folder `layers/<name>`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TerrainLayer {
    /// The name of its folder.
    pub name: String,
    /// The length of one repeat of its pictures on the ground, in metres.
    pub metres: f32,
}

/// The header of a terrain.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainHeader {
    /// Where post (0, 0) of tile (0, 0) of every level is: x and z, in metres.
    pub origin: [f64; 2],
    /// The height of the code 0, in metres.
    pub height_min: f32,
    /// The height of the code 65535, in metres.
    pub height_max: f32,
    /// Cells along one side of a tile, at every level. A tile has one post more.
    pub tile_cells: u32,
    /// The levels, the finest first.
    pub levels: Vec<TerrainLevel>,
    /// The materials of the ground, in the order of their numbers in the index map.
    pub layers: Vec<TerrainLayer>,
    /// The tiles of the finest level that have a map of the distance to the road.
    pub road: BTreeSet<[i32; 2]>,
}

#[derive(Deserialize)]
struct LevelText {
    spacing: f64,
    tiles: Vec<[i32; 2]>,
}

#[derive(Deserialize)]
struct RoadText {
    unit: String,
    tiles: Vec<[i32; 2]>,
}

/// The header as it is written. Lists that this reader does not use (`extra`) are passed over.
#[derive(Deserialize)]
struct Text {
    version: u32,
    origin: [f64; 2],
    height_min: f32,
    height_max: f32,
    tile_cells: u32,
    levels: Vec<LevelText>,
    #[serde(default)]
    layers: Vec<TerrainLayer>,
    #[serde(default)]
    road: Option<RoadText>,
}

impl TerrainHeader {
    /// Reads the text of `terrain.json`.
    ///
    /// # Errors
    ///
    /// When the text is not such a header, or its numbers cannot be: see [`TerrainError`].
    pub fn parse(text: &str) -> Result<Self, TerrainError> {
        let text: Text =
            serde_json::from_str(text).map_err(|err| TerrainError::Header(err.to_string()))?;
        if text.version != 1 {
            return Err(TerrainError::Version(text.version));
        }
        numbers(&text)?;
        let mut levels = Vec::with_capacity(text.levels.len());
        for (level, written) in text.levels.iter().enumerate() {
            levels.push(TerrainLevel {
                spacing: written.spacing,
                tiles: once_each(level, &written.tiles)?,
            });
        }
        nested(&levels)?;
        within_reach(&levels, text.tile_cells)?;
        told_apart(&levels, text.tile_cells, text.origin)?;
        let road = text.road.map(|road| road.tiles).unwrap_or_default();
        let mut once = BTreeSet::new();
        if let Some(twice) = road.iter().find(|tile| !once.insert(**tile)) {
            return Err(TerrainError::RoadTwice(*twice));
        }
        let road = once;
        if let Some(tile) = road.iter().find(|tile| !levels[0].tiles.contains(*tile)) {
            return Err(TerrainError::RoadWithoutGround(*tile));
        }
        Ok(Self {
            origin: text.origin,
            height_min: text.height_min,
            height_max: text.height_max,
            tile_cells: text.tile_cells,
            levels,
            layers: text.layers,
            road,
        })
    }

    /// Posts along one side of a tile.
    #[must_use]
    pub fn posts(&self) -> u32 {
        self.tile_cells + 1
    }

    /// The height of one code step, in metres.
    #[must_use]
    pub fn height_step(&self) -> f32 {
        (self.height_max - self.height_min) / f32::from(u16::MAX)
    }

    /// The height that a code stands for, in metres.
    #[must_use]
    pub fn metres(&self, code: u16) -> f32 {
        self.height_min + f32::from(code) * self.height_step()
    }

    /// The length of a side of a tile of a level, in metres.
    #[must_use]
    pub fn tile_size(&self, level: usize) -> f64 {
        self.levels[level].spacing * f64::from(self.tile_cells)
    }

    /// Where post (0, 0) of a tile is: x and z, in metres.
    #[must_use]
    pub fn corner(&self, at: TileAt) -> [f64; 2] {
        let size = self.tile_size(at.level);
        [
            self.origin[0] + f64::from(at.tile[0]) * size,
            self.origin[1] + f64::from(at.tile[1]) * size,
        ]
    }

    /// Whether the terrain has this tile.
    #[must_use]
    pub fn has(&self, at: TileAt) -> bool {
        let level = self.levels.get(at.level);
        level.is_some_and(|level| level.tiles.contains(&at.tile))
    }

    /// The file of a map of a tile, in the folder of the terrain: `height`, `colour`,
    /// `index` or `road`, with the ending of its form.
    #[must_use]
    pub fn file(map: &str, at: TileAt, ending: &str) -> PathBuf {
        let [i, j] = at.tile;
        PathBuf::from(format!("{map}/L{}/x{i}_z{j}.{ending}", at.level))
    }
}

/// The numbers of the header that stand alone.
fn numbers(text: &Text) -> Result<(), TerrainError> {
    if !text.origin.iter().all(|at| at.is_finite()) {
        return Err(TerrainError::Number("the origin is not a number"));
    }
    let (low, high) = (text.height_min, text.height_max);
    if !low.is_finite() || !high.is_finite() || high <= low {
        return Err(TerrainError::Number("height_max must be above height_min"));
    }
    let highest = f64::from(low.abs().max(high.abs()));
    if highest > LONGEST || (high - low) / f32::from(u16::MAX) < f32::MIN_POSITIVE {
        return Err(TerrainError::Number(
            "the heights are too large or too close for numbers of 32 bits",
        ));
    }
    if !text.tile_cells.is_power_of_two() || text.tile_cells < 4 || text.tile_cells > 1024 {
        return Err(TerrainError::Number(
            "tile_cells must be a power of two from 4 to 1024",
        ));
    }
    if text.levels.is_empty() {
        return Err(TerrainError::Number("there is no level"));
    }
    if text.layers.len() > 255 {
        return Err(TerrainError::Number("there are more than 255 layers"));
    }
    if text.road.as_ref().is_some_and(|road| road.unit != "mm") {
        return Err(TerrainError::Number("the unit of the road map must be mm"));
    }
    let first = text.levels[0].spacing;
    if !first.is_finite() || first <= 0.0 {
        return Err(TerrainError::Number(
            "the spacing of the finest level must be above zero",
        ));
    }
    let is_length = |level: &LevelText| (1.0 / LONGEST..=LONGEST).contains(&level.spacing);
    if !text.levels.iter().all(is_length) {
        return Err(TerrainError::Number(
            "a spacing is too large or too small for numbers of 32 bits",
        ));
    }
    for (level, pair) in text.levels.windows(2).enumerate() {
        let wanted = pair[0].spacing * f64::from(STEP);
        // The spacings are written as decimal numbers: a millionth of one is no difference.
        if ((pair[1].spacing - wanted) / wanted).abs() > 1e-6 {
            return Err(TerrainError::Spacing {
                level: level + 1,
                spacing: pair[1].spacing,
                wanted,
            });
        }
    }
    Ok(())
}

/// The tiles of a level as a set, if none is named twice.
fn once_each(level: usize, tiles: &[[i32; 2]]) -> Result<BTreeSet<[i32; 2]>, TerrainError> {
    let mut set = BTreeSet::new();
    for tile in tiles {
        if !set.insert(*tile) {
            return Err(TerrainError::Twice { level, tile: *tile });
        }
    }
    Ok(set)
}

/// The terrain has a tile, and every tile lies where its posts can be counted: no further
/// than [`FURTHEST_POST`] posts of the finest level from the origin.
fn within_reach(levels: &[TerrainLevel], tile_cells: u32) -> Result<(), TerrainError> {
    if levels.iter().all(|level| level.tiles.is_empty()) {
        return Err(TerrainError::Number("no level has a tile"));
    }
    for (level, of_level) in levels.iter().enumerate() {
        // Posts of the finest level along a side of a tile of this level.
        let times = u32::try_from(level).ok();
        let times = times.and_then(|level| i64::from(STEP).checked_pow(level));
        let side = times.and_then(|times| times.checked_mul(i64::from(tile_cells)));
        let side = side.filter(|side| *side <= FURTHEST_POST);
        let reached = |at: i32| {
            side.is_some_and(|side| {
                let first = i64::from(at) * side;
                first >= -FURTHEST_POST && first + side <= FURTHEST_POST
            })
        };
        if let Some(tile) = of_level
            .tiles
            .iter()
            .find(|tile| !tile.iter().all(|at| reached(*at)))
        {
            return Err(TerrainError::TooFar { level, tile: *tile });
        }
    }
    Ok(())
}

/// Every post has a place of its own in the world in numbers of 32 bits: with the origin of
/// the terrain, no tile goes further from zero than [`FURTHEST_POST`] times the finest spacing,
/// nor than [`LONGEST`], and no two posts of a level side by side are rounded onto one place.
fn told_apart(
    levels: &[TerrainLevel],
    tile_cells: u32,
    origin: [f64; 2],
) -> Result<(), TerrainError> {
    let Some(finest) = levels.first() else {
        return Ok(());
    };
    let too_far = TerrainError::Number(
        "the ground lies too far from the origin of the world for its spacing",
    );
    let furthest = (FURTHEST_POST as f64 * finest.spacing).min(LONGEST);
    for level in levels {
        let size = level.spacing * f64::from(tile_cells);
        let is_near = |(from, at): (&f64, &i32)| {
            let first = from + f64::from(*at) * size;
            first.abs() <= furthest && (first + size).abs() <= furthest
        };
        let all = |tile: &[i32; 2]| origin.iter().zip(tile).all(is_near);
        if !level.tiles.iter().all(all) {
            return Err(too_far);
        }
    }
    // Within that a spacing that is no power of two is rounded, twice for each post.
    for (axis, from) in origin.into_iter().enumerate() {
        for (level, of_level) in (0_u32..).zip(levels) {
            let tiles = of_level.tiles.iter().map(|tile| tile[axis]);
            let columns: BTreeSet<i32> = tiles.collect();
            let post = Posts {
                origin: from as f32,
                spacing: finest.spacing as f32,
                step: 4_i64.saturating_pow(level),
            };
            let cells = i64::from(tile_cells);
            if !columns
                .iter()
                .all(|tile| post.has_places(i64::from(*tile) * cells, cells))
            {
                return Err(too_far);
            }
        }
    }
    Ok(())
}

/// The posts of a level along one axis, placed as the picture places them.
struct Posts {
    origin: f32,
    /// Of the finest level.
    spacing: f32,
    /// From one post of the level to the next, in posts of the finest level.
    step: i64,
}

impl Posts {
    /// Whether the post after each of `cells` posts from `first` on lies further than it. A
    /// GPU may round the product and the sum one after the other or both at once.
    fn has_places(&self, first: i64, cells: i64) -> bool {
        let places = |post: i64| {
            let post = ((first + post) * self.step) as f32;
            let at_once = post.mul_add(self.spacing, self.origin);
            [self.origin + post * self.spacing, at_once]
        };
        (0..cells).all(|post| {
            let [before, after] = [places(post), places(post + 1)];
            before[0] < after[0] && before[1] < after[1]
        })
    }
}

/// Every tile below the coarsest level has the tile of the next level over it.
fn nested(levels: &[TerrainLevel]) -> Result<(), TerrainError> {
    for (level, pair) in levels.windows(2).enumerate() {
        for tile in &pair[0].tiles {
            let over = TileAt { level, tile: *tile }.coarser();
            if !pair[1].tiles.contains(&over.tile) {
                return Err(TerrainError::NoCoarserTile { level, tile: *tile });
            }
        }
    }
    Ok(())
}
