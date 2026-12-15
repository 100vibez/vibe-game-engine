//! Reading the text of a `.vtiles` file.

use serde::Deserialize;
use toml::Spanned;

use super::{Tile, TileGrid, TileGridError};

/// The file as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TilesFile {
    tiles: Spanned<String>,
}

/// The line of a place in the text, counted from 1.
fn line_of(text: &str, at: usize) -> usize {
    1 + text
        .as_bytes()
        .iter()
        .take(at)
        .filter(|byte| **byte == b'\n')
        .count()
}

pub(super) fn read(text: &str) -> Result<TileGrid, TileGridError> {
    let file: TilesFile = toml::from_str(text).map_err(|error| {
        let at = error.span().unwrap_or_default();
        let message = error.message().trim().replace('\n', ", ");
        TileGridError::at_line(line_of(text, at.start), message)
    })?;
    let start = file.tiles.span().start;
    // A string of several lines leaves out a line break right after its quotes.
    let opening = text.get(start..).unwrap_or_default();
    let skipped = ["'''\n", "'''\r\n", "\"\"\"\n", "\"\"\"\r\n"];
    let skipped = skipped.iter().any(|quotes| opening.starts_with(quotes));
    let first_line = line_of(text, start) + usize::from(skipped);
    grid_of(file.tiles.get_ref(), first_line)
}

/// The grid of the text of `tiles`, whose first line is `first_line` of the file.
fn grid_of(tiles: &str, first_line: usize) -> Result<TileGrid, TileGridError> {
    let mut columns: Option<(usize, usize)> = None;
    let mut grid = Vec::new();
    let mut rows = 0_u32;
    for (line, row) in (first_line..).zip(tiles.lines()) {
        let row: Vec<&str> = row.split_whitespace().collect();
        if row.is_empty() {
            continue;
        }
        match columns {
            None => columns = Some((row.len(), line)),
            Some((first, first_at)) if first != row.len() => {
                let message = format!(
                    "the row has {} tiles, and the first row, in line {first_at}, has {first}",
                    row.len()
                );
                return Err(TileGridError::at_line(line, message));
            }
            Some(_) => {}
        }
        for (column, token) in row.into_iter().enumerate() {
            let tile = tile_of(token).map_err(|reason| {
                let message = format!("tile {} of the row, '{token}': {reason}", column + 1);
                TileGridError::at_line(line, message)
            })?;
            grid.push(tile);
        }
        rows = rows.checked_add(1).ok_or_else(|| {
            TileGridError::at_line(line, "the grid has more rows than can be counted")
        })?;
    }
    let Some((columns, _)) = columns else {
        return Err(TileGridError::at_line(first_line, "`tiles` has no tiles"));
    };
    let columns = u32::try_from(columns)
        .map_err(|_| TileGridError::at_line(first_line, "a row has too many tiles"))?;
    Ok(TileGrid {
        columns,
        rows,
        tiles: grid,
    })
}

/// A tile as it is written: `.`, or a number with the letters `x`, `y` and `r`.
fn tile_of(token: &str) -> Result<Option<Tile>, String> {
    if token == "." {
        return Ok(None);
    }
    let digits = token
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(token.len());
    let (number, letters) = token.split_at(digits);
    if number.is_empty() {
        return Err("a tile is the number of a cell, or '.' for none".to_owned());
    }
    let cell: u32 = number
        .parse()
        .map_err(|_| format!("{number} is larger than the number of a cell can be"))?;
    let mut tile = Tile::new(cell);
    for letter in letters.chars() {
        let flag = match letter {
            'x' => &mut tile.mirror_x,
            'y' => &mut tile.mirror_y,
            'r' => &mut tile.turned,
            _ => return Err(format!("'{letter}' is not one of the letters x, y and r")),
        };
        if *flag {
            return Err(format!("the letter '{letter}' is there twice"));
        }
        *flag = true;
    }
    Ok(Some(tile))
}
