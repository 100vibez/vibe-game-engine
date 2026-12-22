//! Read the exact transforms of the raster table for rays.

use super::ObjectTable;
use glam::Mat4;

impl ObjectTable {
    /// The current transform of a material row in this raster table.
    #[must_use]
    pub fn row_transform(&self, row: u32) -> Option<Mat4> {
        self.rows
            .get(row as usize)
            .map(|values| Mat4::from_cols_array_2d(&values.model))
    }
}
