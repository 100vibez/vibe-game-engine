//! Read the geometry and transforms of the raster table for rays.

use super::ObjectTable;
use crate::gi::TraceObject;
use glam::Mat4;
use std::collections::HashSet;

impl ObjectTable {
    /// Simplified copies of the objects that do not move, and their places.
    pub fn trace_objects(&self) -> impl Iterator<Item = (&TraceObject, Mat4)> {
        let moving: HashSet<u32> = self
            .moving
            .keys()
            .map(|index| self.objects[*index].row)
            .collect();
        let still = self.traced.iter().filter(move |t| !moving.contains(&t.row));
        still.map(|object| {
            let row = &self.rows[object.row as usize];
            (object, Mat4::from_cols_array_2d(&row.model))
        })
    }

    /// The current transform of a material row in this raster table.
    #[must_use]
    pub fn row_transform(&self, row: u32) -> Option<Mat4> {
        self.rows
            .get(row as usize)
            .map(|values| Mat4::from_cols_array_2d(&values.model))
    }
}
