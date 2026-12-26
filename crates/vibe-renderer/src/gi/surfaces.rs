//! Probes at the surfaces that can be seen from around the camera (ADR-0191).
//!
//! Space is divided into cells, 1 m wide near the camera and twice as wide with each level
//! beyond. A cell in which rays from the camera find a surface gets a probe at each of its eight
//! corners; cells next to each other share theirs. Rays go in all directions, so a turn of the
//! camera needs no other probes.

use std::collections::BTreeMap;

use glam::{IVec3, Vec3};

/// The width of a cell of level 0, in metres.
pub const FIRST_SPACING: f32 = 1.0;
/// The width of a cell as a part of its distance from the camera.
const PART_OF_DISTANCE: f32 = 0.06;
/// The coarsest level.
const LAST_LEVEL: u32 = 10;
/// Over this part of the distance at which a level ends, the next one is there too, so that the
/// light can pass from one to the other.
const OVERLAP: f32 = 0.2;
/// Looks around after which a cell that no ray found is given up. A look has other rays than the
/// one before, and a far floor, seen flat, is found by few of them.
const KEPT_LOOKS: u32 = 16;
/// How far the camera has to be from where a cell was found last before it is given up, as a part
/// of its distance from there. While the camera stays, nothing is given up, so that the light of
/// a picture at rest does not change.
const GIVEN_UP_AFTER: f32 = 0.02;
/// How far from a surface the light is read, towards the viewer and along the normal, in widths of
/// a cell: as `light_in_cage` in `probes.wgsl` does.
const READ_FROM: (f32, f32) = (0.18, 0.045);
/// A place of the table without a cell.
const EMPTY: u32 = u32::MAX;

/// A cell, or the corner of cells where a probe stands: its level, and its place in widths of a
/// cell of this level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub level: u32,
    pub at: [i32; 3],
}

impl Place {
    fn around(point: Vec3, level: u32) -> Self {
        let at = (point / spacing(level)).floor().as_ivec3();
        Self {
            level,
            at: at.to_array(),
        }
    }

    fn corners(self) -> [Self; 8] {
        std::array::from_fn(|i| {
            let step = IVec3::new(i as i32 & 1, i as i32 >> 1 & 1, i as i32 >> 2);
            Self {
                at: (IVec3::from(self.at) + step).to_array(),
                ..self
            }
        })
    }

    /// Where it is in the world: the lower corner of a cell, or the probe.
    #[must_use]
    pub fn position(self) -> Vec3 {
        IVec3::from(self.at).as_vec3() * spacing(self.level)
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
fn levels_at(distance: f32) -> (u32, Option<u32>) {
    let level = (0..LAST_LEVEL)
        .find(|level| distance <= end_of(*level))
        .unwrap_or(LAST_LEVEL);
    let next = distance > end_of(level) * (1.0 - OVERLAP);
    (level, next.then_some(level + 1))
}

/// What is known of a cell.
#[derive(Debug, Clone, Copy, Default)]
struct Seen {
    /// Whether a ray found it in the look around that goes on.
    found: bool,
    /// Looks around since one found it, and where the camera was then.
    missed: u32,
    from: Vec3,
    /// Whether it has its probes.
    placed: bool,
}

/// A probe, and how many cells use it.
#[derive(Debug, Clone, Copy)]
struct Used {
    index: u32,
    cells: u32,
}

/// The probes at the surfaces, and the cells that they are for.
#[derive(Debug, Clone)]
pub struct SurfaceProbes {
    cells: BTreeMap<Place, Seen>,
    probes: BTreeMap<Place, Used>,
    /// Places in the buffers that no probe has, the next one last.
    free: Vec<u32>,
}

impl SurfaceProbes {
    /// At most `most` probes.
    #[must_use]
    pub fn new(most: u32) -> Self {
        Self {
            cells: BTreeMap::new(),
            probes: BTreeMap::new(),
            free: (0..most).rev().collect(),
        }
    }

    /// Takes in what rays from `eye` found: places of surfaces, with their normals.
    pub fn see(&mut self, eye: Vec3, found: impl IntoIterator<Item = (Vec3, Vec3)>) {
        for (point, normal) in found {
            let (level, next) = levels_at(eye.distance(point));
            let to_eye = (eye - point).normalize_or_zero();
            for level in std::iter::once(level).chain(next) {
                // The cell that the picture reads, and not the one of the surface: a floor can
                // lie on the border of two.
                let away = to_eye * READ_FROM.0 + normal * READ_FROM.1;
                let read = point + away * spacing(level);
                let seen = self.cells.entry(Place::around(read, level)).or_default();
                (seen.found, seen.from) = (true, eye);
            }
        }
    }

    /// Ends a look around: gives up cells that were not found for long, and gives new ones their
    /// probes, nearest `eye` first. Returns the probes that are new, with their places in the
    /// buffers. A probe keeps its place in the buffers for as long as a cell uses it.
    pub fn end_look(&mut self, eye: Vec3) -> Vec<(u32, Place)> {
        for seen in self.cells.values_mut() {
            seen.missed = if seen.found { 0 } else { seen.missed + 1 };
        }
        self.give_up(|cell, seen| {
            let away = eye.distance(seen.from) > GIVEN_UP_AFTER * eye.distance(cell.position());
            seen.missed > 0 && (!seen.placed || (away && seen.missed > KEPT_LOOKS))
        });
        let mut wanted: Vec<_> = self.cells.iter().filter(|(_, seen)| !seen.placed).collect();
        wanted.sort_by(|(a, _), (b, _)| nearness(**a, eye).total_cmp(&nearness(**b, eye)));
        let wanted: Vec<_> = wanted.into_iter().map(|(place, _)| *place).collect();
        let mut new = Vec::new();
        for cell in wanted {
            if !self.place(cell, &mut new) {
                // Cells that were not found this time make room for one that was.
                self.give_up(|_, seen| seen.placed && seen.missed > 0);
                if !self.place(cell, &mut new) {
                    break;
                }
            }
        }
        for seen in self.cells.values_mut() {
            seen.found = false;
        }
        // One that was placed and given up again in the same look is not new.
        new.retain(|(index, place)| self.probes.get(place).is_some_and(|p| p.index == *index));
        new
    }

    /// Gives a cell its probes, unless there are too few left.
    fn place(&mut self, cell: Place, new: &mut Vec<(u32, Place)>) -> bool {
        let corners = cell.corners();
        let missing = corners.iter().filter(|c| !self.probes.contains_key(c));
        if missing.count() > self.free.len() {
            return false;
        }
        for corner in corners {
            if let Some(used) = self.probes.get_mut(&corner) {
                used.cells += 1;
            } else if let Some(index) = self.free.pop() {
                self.probes.insert(corner, Used { index, cells: 1 });
                new.push((index, corner));
            }
        }
        if let Some(seen) = self.cells.get_mut(&cell) {
            seen.placed = true;
        }
        true
    }

    fn give_up(&mut self, which: impl Fn(&Place, &Seen) -> bool) {
        let (probes, free) = (&mut self.probes, &mut self.free);
        self.cells.retain(|cell, seen| {
            if !which(cell, seen) {
                return true;
            }
            for corner in cell.corners().iter().filter(|_| seen.placed) {
                let Some(used) = probes.get_mut(corner) else {
                    continue;
                };
                used.cells -= 1;
                if used.cells == 0 {
                    free.push(used.index);
                    probes.remove(corner);
                }
            }
            false
        });
    }

    /// Probes that are there.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.probes.len() as u32
    }

    /// The cells with their probes as the shaders find them: a table of `rows` rows, a power of
    /// two. The row of a cell is the first free one from [`row_of`] on.
    #[must_use]
    pub fn table(&self, rows: u32) -> Vec<Row> {
        let mut table = vec![Row::NONE; rows as usize];
        for (cell, _) in self.cells.iter().filter(|(_, seen)| seen.placed) {
            let first = row_of(*cell, rows);
            let free = (0..rows)
                .map(|step| ((first + step) & (rows - 1)) as usize)
                .find(|row| table[*row].level == EMPTY);
            if let Some(row) = free {
                let probes = cell.corners().map(|c| self.probes[&c].index as u16);
                table[row] = Row {
                    at: cell.at,
                    level: cell.level,
                    probes,
                };
            }
        }
        table
    }
}

fn nearness(cell: Place, eye: Vec3) -> f32 {
    eye.distance(cell.position() + 0.5 * spacing(cell.level)) / spacing(cell.level)
}

/// A cell in the table, as the shaders read it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Row {
    pub at: [i32; 3],
    /// `u32::MAX` for a row without a cell.
    pub level: u32,
    pub probes: [u16; 8],
}

impl Row {
    const NONE: Self = Self {
        at: [0; 3],
        level: EMPTY,
        probes: [0; 8],
    };
}

/// The first row in which a cell can be, of a table of `rows`, a power of two.
#[must_use]
pub fn row_of(cell: Place, rows: u32) -> u32 {
    let mut hash = cell.level.wrapping_mul(0x9e37_79b9);
    for at in cell.at {
        hash = (hash ^ at as u32).wrapping_mul(0x85eb_ca6b);
        hash ^= hash >> 15;
    }
    hash & (rows - 1)
}

#[cfg(test)]
mod tests;
