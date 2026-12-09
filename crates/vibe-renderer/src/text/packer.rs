//! Places rectangles in a square, row by row. Needs no GPU.

/// Rows ("shelves") are made a little higher than the first rectangle that opens them, so that
/// glyphs of nearly the same height share a row.
const ROW_ROUNDING: u32 = 4;

/// Places rectangles in a square of a fixed size. Space is given back only all at once, with
/// [`Self::clear`].
#[derive(Debug)]
pub(crate) struct ShelfPacker {
    size: u32,
    rows: Vec<Row>,
    bottom: u32,
}

#[derive(Debug)]
struct Row {
    y: u32,
    height: u32,
    used: u32,
}

impl ShelfPacker {
    pub(crate) fn new(size: u32) -> Self {
        Self {
            size,
            rows: Vec::new(),
            bottom: 0,
        }
    }

    /// Finds a place for a rectangle and returns its top left corner, or `None` when the
    /// square is full.
    pub(crate) fn allocate(&mut self, width: u32, height: u32) -> Option<[u32; 2]> {
        if width > self.size || height > self.size {
            return None;
        }
        let size = self.size;
        let best = self
            .rows
            .iter_mut()
            .filter(|row| row.height >= height && row.used + width <= size)
            .min_by_key(|row| row.height);
        if let Some(row) = best {
            let place = [row.used, row.y];
            row.used += width;
            return Some(place);
        }
        let row_height = height.next_multiple_of(ROW_ROUNDING).min(self.size);
        if self.bottom + row_height > self.size {
            return None;
        }
        self.rows.push(Row {
            y: self.bottom,
            height: row_height,
            used: width,
        });
        let place = [0, self.bottom];
        self.bottom += row_height;
        Some(place)
    }

    /// Gives all space back.
    pub(crate) fn clear(&mut self) {
        self.rows.clear();
        self.bottom = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangles_do_not_overlap_and_stay_inside() {
        let mut packer = ShelfPacker::new(64);
        let mut placed: Vec<[u32; 4]> = Vec::new();
        for i in 0..200u32 {
            let (width, height) = (3 + i % 7, 2 + i % 11);
            let Some([x, y]) = packer.allocate(width, height) else {
                break;
            };
            assert!(x + width <= 64 && y + height <= 64);
            for other in &placed {
                let apart = x >= other[0] + other[2]
                    || other[0] >= x + width
                    || y >= other[1] + other[3]
                    || other[1] >= y + height;
                assert!(apart, "{x},{y} {width}x{height} overlaps {other:?}");
            }
            placed.push([x, y, width, height]);
        }
        assert!(placed.len() > 40, "only {} fit", placed.len());
    }

    #[test]
    fn a_full_square_refuses_and_clear_gives_the_space_back() {
        let mut packer = ShelfPacker::new(16);
        assert_eq!(packer.allocate(17, 1), None);
        for _ in 0..4 {
            assert!(packer.allocate(16, 4).is_some());
        }
        assert_eq!(packer.allocate(1, 1), None);
        packer.clear();
        assert_eq!(packer.allocate(16, 16), Some([0, 0]));
    }
}
