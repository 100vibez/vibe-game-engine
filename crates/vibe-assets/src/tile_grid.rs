//! Tile maps: one layer of a map as a grid of tiles, each a cell of a sheet (REQ-ASSET-028,
//! `docs/decisions/ADR-0081-tile-maps.md`).

mod file;

use std::fmt;

/// One layer of a tile map: a grid of tiles, each the number of a cell of a sheet, or empty.
///
/// A person writes it as a file whose name ends in `.vtiles`, in TOML. The grid is one text:
/// a line for each row, from the top one down, and in a line the tiles of the row from left to
/// right, apart by spaces. A tile is the number of a cell, or `.` for none. Letters after the
/// number change how it is shown: `x` mirrors it from left to right, `y` from top to bottom,
/// and `r` turns it by a quarter turn to the left, after the mirrors.
///
/// ```
/// use vibe_assets::{Tile, TileGrid};
///
/// let grid = TileGrid::parse(r#"
///     tiles = '''
///     0 0 1 .
///     2 3x 3r 3xy
///     '''
/// "#).expect("a grid");
///
/// assert_eq!((grid.columns(), grid.rows()), (4, 2));
/// assert_eq!(grid.tile(2, 0), Some(Tile::new(1)));
/// assert_eq!(grid.tile(3, 0), None);
/// assert_eq!(grid.tile(1, 1), Some(Tile { mirror_x: true, ..Tile::new(3) }));
/// ```
///
/// Which picture a cell shows is in the sheet that the layer names. One change of a tile
/// changes one line of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileGrid {
    columns: u32,
    rows: u32,
    /// Row by row, from the top one.
    tiles: Vec<Option<Tile>>,
}

/// One tile of a [`TileGrid`]: a cell of a sheet, and how it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tile {
    /// The cell of the grid of the sheet, counted from 0 as the sheet counts them.
    pub cell: u32,
    /// Whether left and right change places.
    pub mirror_x: bool,
    /// Whether top and bottom change places.
    pub mirror_y: bool,
    /// Whether it is turned by a quarter turn to the left, after the mirrors. Its top is then
    /// at the left.
    pub turned: bool,
}

impl Tile {
    /// A cell, shown as it is in the picture.
    #[must_use]
    pub const fn new(cell: u32) -> Self {
        Self {
            cell,
            mirror_x: false,
            mirror_y: false,
            turned: false,
        }
    }
}

impl TileGrid {
    /// Reads the text of a `.vtiles` file.
    ///
    /// # Errors
    ///
    /// [`TileGridError`] with the line of the first thing that is wrong: text that is not
    /// TOML, a field that the file does not have, a grid without tiles, a row that has
    /// another number of tiles than the first one, and a tile that is not a number with
    /// letters of `x`, `y` and `r`, or `.`.
    pub fn parse(text: &str) -> Result<Self, TileGridError> {
        file::read(text)
    }

    /// The number of tiles in a row.
    #[must_use]
    pub fn columns(&self) -> u32 {
        self.columns
    }

    /// The number of rows.
    #[must_use]
    pub fn rows(&self) -> u32 {
        self.rows
    }

    /// The tile in a column, counted from the left, and a row, counted from the top, both from
    /// 0. `None` where there is none, also outside the grid.
    #[must_use]
    pub fn tile(&self, column: u32, row: u32) -> Option<Tile> {
        if column >= self.columns || row >= self.rows {
            return None;
        }
        let at = row as usize * self.columns as usize + column as usize;
        self.tiles[at]
    }
}

/// What is wrong with a `.vtiles` file, in one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileGridError {
    line: usize,
    message: String,
}

impl TileGridError {
    fn at_line(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }

    /// The line of the file, counted from 1.
    #[must_use]
    pub fn line(&self) -> usize {
        self.line
    }
}

impl fmt::Display for TileGridError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for TileGridError {}

#[cfg(test)]
mod tests;
