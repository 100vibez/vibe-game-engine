//! Ground from a grid of heights, as a collider (REQ-PHYS-046).
//!
//! The grid is made into the shape of the library once, when the collider is made, and
//! the collider holds that shape: a large ground is millions of heights, and they are
//! kept once. So a scene does not hold the heights either. What makes the collider, for
//! example the engine from the files of a terrain, makes it again when the scene is read.

use std::fmt;

use rapier3d::parry::shape::{HeightField, HeightFieldCellStatus, HeightFieldFlags};
use rapier3d::parry::utils::Array2;
use rapier3d::prelude::SharedShape;
use serde::{Deserialize, Serialize};

use super::{Collider, ColliderShape};

/// A grid of heights to make a collider from. The middle of the grid is at the place of
/// the entity, and a height is counted from there.
#[derive(Debug, Clone, Copy)]
pub struct HeightGrid<'a> {
    /// Posts along x and along z: at least two each.
    pub posts: [u32; 2],
    /// The distance between two posts, in metres.
    pub spacing: f32,
    /// The height of every post, in metres, by rows: rows go to +z, and in a row the posts
    /// go to +x.
    pub heights: &'a [f32],
    /// For every cell, by rows, whether it has no ground: a body falls through it and a
    /// cast passes it. Empty: every cell has ground.
    pub holes: &'a [bool],
}

/// The collider of a grid of heights: [`ColliderShape::Heights`].
///
/// Each cell is two triangles, with their common edge from the post at +z to the post at
/// +x. A body slides over the edges between the cells without bumping at them.
///
/// ```
/// use vibe_physics::{Collider, HeightGrid};
///
/// // A slope of three by three posts, two metres apart.
/// let heights = [0.0, 0.0, 0.0, 0.5, 0.5, 0.5, 1.0, 1.0, 1.0];
/// let grid = HeightGrid { posts: [3, 3], spacing: 2.0, heights: &heights, holes: &[] };
/// let ground = Collider::heights(&grid).expect("a grid that can be a collider");
/// ```
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct HeightsShape {
    /// A scene does not hold it.
    #[serde(skip)]
    made: Option<Made>,
}

#[derive(Clone)]
struct Made {
    posts: [u32; 2],
    spacing: f32,
    lowest: f32,
    highest: f32,
    shape: SharedShape,
}

impl HeightsShape {
    /// The shape of a grid. `None` when the grid cannot be a collider: fewer than two
    /// posts along a side, a spacing that is not above zero, a count of heights or of
    /// holes that is not that of the posts, or a height that is not a number.
    #[must_use]
    pub fn new(grid: &HeightGrid<'_>) -> Option<Self> {
        let [columns, rows] = grid.posts.map(|posts| posts as usize);
        let cells = columns.checked_sub(1)? * rows.checked_sub(1)?;
        let right_counts = grid.heights.len() == columns * rows
            && (grid.holes.is_empty() || grid.holes.len() == cells);
        let spaced = grid.spacing.is_finite() && grid.spacing > 0.0;
        if cells == 0 || !right_counts || !spaced || !grid.heights.iter().all(|h| h.is_finite()) {
            return None;
        }
        // The library wants column by column.
        let by_column = (0..columns)
            .flat_map(|column| (0..rows).map(move |row| grid.heights[row * columns + column]));
        let heights = Array2::new(rows, columns, by_column.collect());
        let size = [columns - 1, rows - 1].map(|cells| cells as f32 * grid.spacing);
        let scale = glam::Vec3::new(size[0], 1.0, size[1]);
        let flags = HeightFieldFlags::FIX_INTERNAL_EDGES;
        let mut field = HeightField::with_flags(heights, scale, flags);
        for (cell, _) in grid.holes.iter().enumerate().filter(|(_, hole)| **hole) {
            let (row, column) = (cell / (columns - 1), cell % (columns - 1));
            field.set_cell_status(row, column, HeightFieldCellStatus::CELL_REMOVED);
        }
        let lowest = grid.heights.iter().copied().fold(f32::INFINITY, f32::min);
        let highest = grid
            .heights
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        Some(Self {
            made: Some(Made {
                posts: grid.posts,
                spacing: grid.spacing,
                lowest,
                highest,
                shape: SharedShape::new(field),
            }),
        })
    }

    /// Posts along x and along z. `None` for a shape that a scene was read with, which has
    /// no heights.
    #[must_use]
    pub fn posts(&self) -> Option<[u32; 2]> {
        Some(self.made.as_ref()?.posts)
    }

    /// The distance between two posts, in metres.
    #[must_use]
    pub fn spacing(&self) -> Option<f32> {
        Some(self.made.as_ref()?.spacing)
    }

    /// Half of what the grid covers along x, y and z around its middle, and the height of
    /// the middle of that box: for the bounds of the collider.
    #[must_use]
    pub fn half_extents(&self) -> Option<(glam::Vec3, f32)> {
        let made = self.made.as_ref()?;
        let half = made
            .posts
            .map(|posts| (posts - 1) as f32 * made.spacing / 2.0);
        let tall = (made.highest - made.lowest) / 2.0;
        let middle = f32::midpoint(made.highest, made.lowest);
        Some((glam::Vec3::new(half[0], tall, half[1]), middle))
    }

    /// The shape of the library.
    pub(crate) fn shared(&self) -> Option<&SharedShape> {
        Some(&self.made.as_ref()?.shape)
    }
}

impl fmt::Debug for HeightsShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("HeightsShape");
        match &self.made {
            Some(made) => shown
                .field("posts", &made.posts)
                .field("spacing", &made.spacing),
            None => shown.field("made", &"nothing"),
        };
        shown.finish()
    }
}

impl Collider {
    /// A collider of a grid of heights, for a body that does not move: the ground. `None`
    /// when the grid cannot be a collider (see [`HeightsShape::new`]).
    #[must_use]
    pub fn heights(grid: &HeightGrid<'_>) -> Option<Self> {
        Some(Self::new(ColliderShape::Heights(HeightsShape::new(grid)?)))
    }
}
