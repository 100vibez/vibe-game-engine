//! Sheets: pictures with many small ones, and the lists of frames that sprites play
//! (REQ-ASSET-027, `docs/decisions/ADR-0044-sheets-and-frame-lists.md`).

mod file;

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

/// A sheet: a picture, its cells, its named rectangles, and lists of frames with times.
///
/// A person writes it as a file whose name ends in `.vsheet`, in TOML:
///
/// ```
/// use std::time::Duration;
/// use vibe_assets::Sheet;
///
/// let sheet = Sheet::parse(r#"
///     picture = "sprites/hero.png"
///
///     [grid]
///     cell = [16, 24]
///     columns = 8
///     rows = 2
///
///     [rects]
///     sword = [0, 48, 32, 16]
///
///     [lists.walk]
///     time = 0.1
///     frames = [8, 9, 10, { cell = 11, time = 0.25 }]
/// "#).expect("a sheet");
///
/// assert_eq!(sheet.cell(9), Some([16, 24, 16, 24]));
/// assert_eq!(sheet.rect("sword"), Some([0, 48, 32, 16]));
/// let walk = sheet.list("walk").expect("the list");
/// assert_eq!(walk.length(), Duration::from_millis(550));
/// ```
///
/// A rectangle is its left edge, its upper edge, its width and its height, in pixels of the
/// picture from the top left corner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    picture: String,
    grid: Option<Grid>,
    rects: BTreeMap<String, [u32; 4]>,
    lists: BTreeMap<String, FrameList>,
}

/// Equal cells, from the top left corner of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Grid {
    /// The width and the height of a cell. Neither is 0.
    cell: [u32; 2],
    columns: u32,
    rows: u32,
}

impl Grid {
    fn count(&self) -> u64 {
        u64::from(self.columns) * u64::from(self.rows)
    }

    /// The width and the height of all the cells together.
    fn size(&self) -> [u64; 2] {
        let [width, height] = self.cell.map(u64::from);
        [
            width * u64::from(self.columns),
            height * u64::from(self.rows),
        ]
    }

    fn rect(&self, cell: u32) -> Option<[u32; 4]> {
        if u64::from(cell) >= self.count() {
            return None;
        }
        let [width, height] = self.cell;
        let x = (cell % self.columns).checked_mul(width)?;
        let y = (cell / self.columns).checked_mul(height)?;
        Some([x, y, width, height])
    }
}

/// The frames that a sprite shows one after another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameList {
    /// At least one.
    frames: Vec<SheetFrame>,
    /// When each frame ends, from the start of the list.
    ends: Vec<Duration>,
}

/// One frame of a [`FrameList`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SheetFrame {
    /// The part of the picture: left edge, upper edge, width and height.
    pub rect: [u32; 4],
    /// How long it is shown. Above 0.
    pub time: Duration,
}

impl Sheet {
    /// Reads the text of a sheet file.
    ///
    /// # Errors
    ///
    /// [`SheetError`] with the line and the entry of the first thing that is wrong: text that
    /// is not TOML, a field that a sheet does not have, a rectangle without a size, a list
    /// without frames, a frame outside the grid or with a name that no rectangle has, and a
    /// time that is not above 0.
    pub fn parse(text: &str) -> Result<Self, SheetError> {
        file::read(text)
    }

    /// The picture, as the path of its file against the asset root.
    #[must_use]
    pub fn picture(&self) -> &str {
        &self.picture
    }

    /// The rectangle of a cell of the grid. The cells are counted from 0, from left to right
    /// and then from the upper row to the lower ones.
    #[must_use]
    pub fn cell(&self, cell: u32) -> Option<[u32; 4]> {
        self.grid.as_ref()?.rect(cell)
    }

    /// The rectangle of a name.
    #[must_use]
    pub fn rect(&self, name: &str) -> Option<[u32; 4]> {
        self.rects.get(name).copied()
    }

    /// The list of a name.
    #[must_use]
    pub fn list(&self, name: &str) -> Option<&FrameList> {
        self.lists.get(name)
    }

    /// The names of the rectangles, sorted.
    pub fn rect_names(&self) -> impl Iterator<Item = &str> {
        self.rects.keys().map(String::as_str)
    }

    /// The names of the lists, sorted.
    pub fn list_names(&self) -> impl Iterator<Item = &str> {
        self.lists.keys().map(String::as_str)
    }

    /// Checks that the grid and every rectangle are inside a picture of this size.
    ///
    /// The engine does it when the picture of the sheet is loaded: before that, nobody knows
    /// its size.
    ///
    /// # Errors
    ///
    /// [`SheetError`] with the grid or the name of the first rectangle that reaches out.
    pub fn check_picture(&self, width: u32, height: u32) -> Result<(), SheetError> {
        let [all_x, all_y] = [width, height].map(u64::from);
        let out_of = |what: String| {
            let picture = &self.picture;
            let message = format!("{what} of the picture '{picture}', {width}x{height} pixels");
            Err(SheetError::of_entry(message))
        };
        if let Some(grid) = &self.grid {
            let [x, y] = grid.size();
            if x > all_x || y > all_y {
                return out_of(format!("the grid needs {x}x{y} pixels and reaches out"));
            }
        }
        for (name, [x, y, width, height]) in &self.rects {
            let end = |first: &u32, size: &u32| u64::from(*first) + u64::from(*size);
            if end(x, width) > all_x || end(y, height) > all_y {
                return out_of(format!(
                    "the rectangle '{name}' [{x}, {y}, {width}, {height}] reaches out"
                ));
            }
        }
        Ok(())
    }
}

impl FrameList {
    /// `None` without a frame, and when the times together are more than a [`Duration`].
    fn new(frames: Vec<SheetFrame>) -> Option<Self> {
        let mut end = Duration::ZERO;
        let mut ends = Vec::with_capacity(frames.len());
        for frame in &frames {
            end = end.checked_add(frame.time)?;
            ends.push(end);
        }
        (!frames.is_empty()).then_some(Self { frames, ends })
    }

    /// The frames, in their order. There is at least one.
    #[must_use]
    pub fn frames(&self) -> &[SheetFrame] {
        &self.frames
    }

    /// The time of all the frames together.
    #[must_use]
    pub fn length(&self) -> Duration {
        self.ends.last().copied().unwrap_or_default()
    }

    /// The place in [`Self::frames`] of the frame that is shown at a time from the start of
    /// the list. From the end of the list on it is the last one.
    #[must_use]
    pub fn frame_at(&self, time: Duration) -> usize {
        let passed = self.ends.partition_point(|end| *end <= time);
        passed.min(self.frames.len() - 1)
    }

    /// When a frame ends, from the start of the list.
    #[must_use]
    pub fn end_of(&self, frame: usize) -> Option<Duration> {
        self.ends.get(frame).copied()
    }
}

/// What is wrong with a sheet, in one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetError {
    line: Option<usize>,
    message: String,
}

impl SheetError {
    fn at_line(line: usize, message: impl Into<String>) -> Self {
        Self {
            line: Some(line),
            message: message.into(),
        }
    }

    /// An error whose message names the entry of the sheet.
    fn of_entry(message: String) -> Self {
        Self {
            line: None,
            message,
        }
    }

    /// The line of the file, counted from 1. `None` for an error that was found with the
    /// picture: its message names the grid or the rectangle.
    #[must_use]
    pub fn line(&self) -> Option<usize> {
        self.line
    }
}

impl fmt::Display for SheetError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(out, "line {line}: ")?;
        }
        out.write_str(&self.message)
    }
}

impl std::error::Error for SheetError {}

#[cfg(test)]
mod tests;
