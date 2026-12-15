//! The outline of the solid tiles of a grid, as straight pieces along the lines of the grid
//! (ADR-0107).
//!
//! Each piece is as long as the outline is straight on its line, so that nothing that
//! slides along the outline meets the end of one piece and the start of the next.

use glam::Vec2;

/// A line of the grid. `Across(n)` runs from left to right at the upper edge of row `n`, so
/// `Across(rows)` is the lower edge of the grid. `Down(n)` runs from top to bottom at the
/// left edge of column `n`, so `Down(columns)` is the right edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Line {
    Across(u32),
    Down(u32),
}

/// A straight piece of the outline on a line, from tile `start` to tile `end` along the
/// line. The solid tiles are on one side of it: before the line (above an `Across` line, to
/// the left of a `Down` line) or after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Piece {
    pub start: u32,
    pub end: u32,
    pub solid_before: bool,
}

/// The size of a grid and which of its tiles are solid.
pub(crate) struct Grid<F> {
    pub columns: u32,
    pub rows: u32,
    pub solid: F,
}

impl<F: Fn(u32, u32) -> bool> Grid<F> {
    /// Whether the tile is solid. Tiles outside the grid are not.
    fn at(&self, column: Option<u32>, row: Option<u32>) -> bool {
        match (column, row) {
            (Some(column), Some(row)) if column < self.columns && row < self.rows => {
                (self.solid)(column, row)
            }
            _ => false,
        }
    }

    /// Every line of the grid.
    pub fn lines(&self) -> impl Iterator<Item = Line> {
        let across = (0..=self.rows).map(Line::Across);
        across.chain((0..=self.columns).map(Line::Down))
    }

    /// Whether the tiles before and after a line, at a place along it, are solid.
    fn sides(&self, line: Line, at: u32) -> (bool, bool) {
        match line {
            Line::Across(n) => (
                self.at(Some(at), n.checked_sub(1)),
                self.at(Some(at), Some(n)),
            ),
            Line::Down(n) => (
                self.at(n.checked_sub(1), Some(at)),
                self.at(Some(n), Some(at)),
            ),
        }
    }

    /// The pieces of the outline on a line, from its start.
    pub fn pieces_on(&self, line: Line) -> Vec<Piece> {
        let length = match line {
            Line::Across(_) => self.columns,
            Line::Down(_) => self.rows,
        };
        let mut pieces: Vec<Piece> = Vec::new();
        for at in 0..length {
            let (before, after) = self.sides(line, at);
            if before == after {
                continue;
            }
            match pieces.last_mut() {
                Some(last) if last.end == at && last.solid_before == before => last.end += 1,
                _ => pieces.push(Piece {
                    start: at,
                    end: at + 1,
                    solid_before: before,
                }),
            }
        }
        pieces
    }
}

/// The lines along the four edges of a tile.
pub(crate) fn lines_around(column: u32, row: u32) -> [Line; 4] {
    [
        Line::Across(row),
        Line::Across(row + 1),
        Line::Down(column),
        Line::Down(column + 1),
    ]
}

/// The two ends of a piece in the plane of the layer, whose upper left corner is at 0, 0,
/// with tiles of `tile` units: columns go to +X and rows to -Y.
pub(crate) fn ends(line: Line, piece: Piece, tile: Vec2) -> (Vec2, Vec2) {
    let (start, end) = (piece.start as f32, piece.end as f32);
    match line {
        Line::Across(n) => {
            let y = -(n as f32) * tile.y;
            (Vec2::new(start * tile.x, y), Vec2::new(end * tile.x, y))
        }
        Line::Down(n) => {
            let x = n as f32 * tile.x;
            (Vec2::new(x, -start * tile.y), Vec2::new(x, -end * tile.y))
        }
    }
}
