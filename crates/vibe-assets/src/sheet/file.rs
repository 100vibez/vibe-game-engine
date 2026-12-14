//! Reading the text of a sheet file.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::time::Duration;

use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use toml::Spanned;

use super::{FrameList, Grid, Sheet, SheetError, SheetFrame};

/// The file as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SheetFile {
    picture: Spanned<String>,
    grid: Option<Spanned<GridEntry>>,
    #[serde(default)]
    rects: BTreeMap<String, Spanned<[u32; 4]>>,
    #[serde(default)]
    lists: BTreeMap<String, ListEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GridEntry {
    cell: [u32; 2],
    columns: u32,
    rows: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListEntry {
    /// The seconds of each frame without a time of its own.
    time: Option<Spanned<f64>>,
    frames: Spanned<Vec<Spanned<FrameEntry>>>,
}

/// A frame: the number of a cell, the name of a rectangle, or a table with one of them.
struct FrameEntry {
    part: Part,
    time: Option<f64>,
}

enum Part {
    Cell(u32),
    Rect(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameTable {
    cell: Option<u32>,
    rect: Option<String>,
    time: Option<f64>,
}

impl<'de> Deserialize<'de> for FrameEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(FrameVisitor)
    }
}

struct FrameVisitor;

impl<'de> Visitor<'de> for FrameVisitor {
    type Value = FrameEntry;

    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(
            "the number of a cell, the name of a rectangle, or a table such as \
             { cell = 3, time = 0.2 }",
        )
    }

    fn visit_i64<E: Error>(self, cell: i64) -> Result<FrameEntry, E> {
        let cell = u32::try_from(cell)
            .map_err(|_| E::custom(format!("{cell} is not the number of a cell")))?;
        let part = Part::Cell(cell);
        Ok(FrameEntry { part, time: None })
    }

    fn visit_str<E: Error>(self, name: &str) -> Result<FrameEntry, E> {
        let part = Part::Rect(name.to_owned());
        Ok(FrameEntry { part, time: None })
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<FrameEntry, A::Error> {
        let table = FrameTable::deserialize(MapAccessDeserializer::new(map))?;
        let part = match (table.cell, table.rect) {
            (Some(cell), None) => Part::Cell(cell),
            (None, Some(name)) => Part::Rect(name),
            _ => return Err(A::Error::custom("a frame has either a `cell` or a `rect`")),
        };
        Ok(FrameEntry {
            part,
            time: table.time,
        })
    }
}

/// The text of the file, to find the lines of what is wrong.
struct Text<'a>(&'a str);

impl Text<'_> {
    fn error(&self, at: Range<usize>, message: impl Into<String>) -> SheetError {
        let before = self.0.as_bytes().iter().take(at.start);
        let line = 1 + before.filter(|byte| **byte == b'\n').count();
        SheetError::at_line(line, message)
    }
}

pub(super) fn read(text: &str) -> Result<Sheet, SheetError> {
    let file: SheetFile = toml::from_str(text).map_err(|error| {
        let at = error.span().unwrap_or_default();
        Text(text).error(at, error.message().trim().replace('\n', ", "))
    })?;
    let text = Text(text);
    if file.picture.get_ref().trim().is_empty() {
        return Err(text.error(file.picture.span(), "`picture` names no file"));
    }
    let mut sheet = Sheet {
        picture: file.picture.into_inner(),
        grid: file.grid.map(|grid| grid_of(&text, &grid)).transpose()?,
        rects: BTreeMap::new(),
        lists: BTreeMap::new(),
    };
    for (name, rect) in file.rects {
        let [_, _, width, height] = *rect.get_ref();
        if width == 0 || height == 0 {
            let message = format!("the rectangle '{name}' has no width or no height");
            return Err(text.error(rect.span(), message));
        }
        sheet.rects.insert(name, rect.into_inner());
    }
    for (name, entry) in file.lists {
        let list = list_of(&text, &sheet, &name, &entry)?;
        sheet.lists.insert(name, list);
    }
    Ok(sheet)
}

fn grid_of(text: &Text<'_>, entry: &Spanned<GridEntry>) -> Result<Grid, SheetError> {
    let GridEntry {
        cell,
        columns,
        rows,
    } = *entry.get_ref();
    let grid = Grid {
        cell,
        columns,
        rows,
    };
    if cell.contains(&0) || grid.count() == 0 {
        let message = "the grid needs a `cell` with a width and a height, and at least one of \
                       `columns` and of `rows`";
        return Err(text.error(entry.span(), message));
    }
    if grid.size().iter().any(|size| *size > u64::from(u32::MAX)) {
        return Err(text.error(entry.span(), "the grid is larger than a picture can be"));
    }
    Ok(grid)
}

fn list_of(
    text: &Text<'_>,
    sheet: &Sheet,
    name: &str,
    entry: &ListEntry,
) -> Result<FrameList, SheetError> {
    let all = match &entry.time {
        None => None,
        Some(time) => Some(time_of(*time.get_ref()).map_err(|reason| {
            let message = format!("the list '{name}': {reason}");
            text.error(time.span(), message)
        })?),
    };
    let mut frames = Vec::with_capacity(entry.frames.get_ref().len());
    for (index, frame) in entry.frames.get_ref().iter().enumerate() {
        let read = frame_of(sheet, frame.get_ref(), all).map_err(|reason| {
            let number = index + 1;
            let message = format!("the list '{name}', frame {number}: {reason}");
            text.error(frame.span(), message)
        })?;
        frames.push(read);
    }
    if frames.is_empty() {
        let message = format!("the list '{name}' has no frames");
        return Err(text.error(entry.frames.span(), message));
    }
    FrameList::new(frames).ok_or_else(|| {
        let message = format!("the list '{name}' is too long");
        text.error(entry.frames.span(), message)
    })
}

fn frame_of(
    sheet: &Sheet,
    entry: &FrameEntry,
    all: Option<Duration>,
) -> Result<SheetFrame, String> {
    let rect = match &entry.part {
        Part::Cell(cell) => sheet.cell(*cell).ok_or_else(|| match &sheet.grid {
            Some(grid) => format!(
                "there is no cell {cell}: the grid has {} cells, counted from 0",
                grid.count()
            ),
            None => format!("there is no cell {cell}: the sheet has no `[grid]`"),
        })?,
        Part::Rect(name) => sheet
            .rect(name)
            .ok_or_else(|| format!("no rectangle has the name '{name}'"))?,
    };
    let time = match entry.time {
        Some(time) => time_of(time)?,
        None => all.ok_or("it has no `time`, and the list has none for all its frames")?,
    };
    Ok(SheetFrame { rect, time })
}

/// A time in seconds, as it is written. It is kept in whole nanoseconds, so that adding times
/// is exact.
fn time_of(seconds: f64) -> Result<Duration, String> {
    let time = Duration::try_from_secs_f64(seconds).ok();
    time.filter(|time| !time.is_zero())
        .ok_or_else(|| format!("the time {seconds} is not a number of seconds above 0"))
}
