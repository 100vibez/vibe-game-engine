//! Where the cells of the probes at surfaces are, and how wide (`probe_cells.wgsl`).

use glam::{IVec3, Vec3};

/// The width of a cell of level 0, in metres.
const FIRST_SPACING: f32 = 1.0;
/// Where the corners of the cells begin, in metres. Floors and walls often stand at whole and half
/// metres. A probe right on one has no side of it, and can come to stand behind it.
const LATTICE_AT: Vec3 = Vec3::new(0.37, 0.41, 0.33);
/// The width of a cell as a part of its distance from the camera.
const PART_OF_DISTANCE: f32 = 0.08;
/// The width of a cell under a roof as a part of the width of the room.
const PART_OF_WIDTH: f32 = 0.34;
/// The coarsest level.
const LAST_LEVEL: u32 = 10;
/// Over this part of the distance at which a level ends, the next one is there too, so that the
/// light can pass from one to the other.
const OVERLAP: f32 = 0.2;

/// A cell, or the corner of cells where a probe stands: its level, and its place in widths of a
/// cell of this level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub level: u32,
    pub at: [i32; 3],
}

impl Place {
    pub fn around(point: Vec3, level: u32) -> Self {
        let at = ((point - LATTICE_AT) / spacing(level)).floor().as_ivec3();
        Self {
            level,
            at: at.to_array(),
        }
    }

    pub fn corners(self) -> [Self; 8] {
        std::array::from_fn(|i| {
            let step = IVec3::new(i as i32 & 1, i as i32 >> 1 & 1, i as i32 >> 2);
            Self {
                at: (IVec3::from(self.at) + step).to_array(),
                ..self
            }
        })
    }

    /// How far the middle of the cell is from `eye`.
    pub fn distance(self, eye: Vec3) -> f32 {
        eye.distance(self.position() + 0.5 * spacing(self.level))
    }

    /// Where it is in the world: the lower corner of a cell, or the probe.
    #[must_use]
    pub fn position(self) -> Vec3 {
        LATTICE_AT + IVec3::from(self.at).as_vec3() * spacing(self.level)
    }
}

/// The width of the cells of a level.
#[must_use]
pub fn spacing(level: u32) -> f32 {
    FIRST_SPACING * (1_u32 << level.min(LAST_LEVEL)) as f32
}

/// The distance from the camera at which a level ends.
fn end_of(level: u32) -> f32 {
    if level >= LAST_LEVEL {
        return f32::MAX;
    }
    spacing(level) / PART_OF_DISTANCE
}

/// The level at a distance, and the next one where it is there too.
pub fn levels_at(distance: f32) -> (u32, Option<u32>) {
    let level = (0..LAST_LEVEL)
        .find(|level| distance <= end_of(*level))
        .unwrap_or(LAST_LEVEL);
    let next = distance > end_of(level) * (1.0 - OVERLAP);
    (level, next.then_some(level + 1))
}

/// The narrowest level for a surface in a room of this width.
pub fn level_of_width(width: f32) -> u32 {
    let widest = width * PART_OF_WIDTH;
    (0..LAST_LEVEL)
        .take_while(|level| spacing(level + 1) <= widest)
        .count() as u32
}
