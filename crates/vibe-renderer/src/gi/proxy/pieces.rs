//! What each piece of a mesh gives to its simplified copy, so that a copy of some of them can be
//! made (REQ-RND-163, criterion 4).

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasherDefault;

use glam::{IVec3, Vec3};

use super::super::surfaces::PlaceHasher;
use super::ProxyMesh;
use crate::mesh::MeshChunk;
use crate::objects::Bounds;

/// Making the copy of a large mesh is mostly looking up cells, and the hash of the standard library
/// takes several times as long.
type Quick = BuildHasherDefault<PlaceHasher>;

/// Triangles whose vertices are joined in the cells of a grid. Each cell has the sum of the
/// places in it and their number, so that several of these can be added up.
#[derive(Debug, Default)]
pub(super) struct Joined {
    cells: Vec<(IVec3, Vec3, f32)>,
    /// The cells of each triangle that does not become flat. No two are the same.
    triangles: Vec<[u32; 3]>,
}

impl Joined {
    pub fn new(triangles: &[[u32; 3]], position: impl Fn(&u32) -> Vec3, cell: f32) -> Self {
        let mut joined = Self::default();
        let mut numbers = HashMap::default();
        let mut known = HashSet::<_, Quick>::default();
        for triangle in triangles {
            let corners = triangle.each_ref().map(&position);
            let cells = corners.map(|place| joined.add(&mut numbers, place, cell));
            if !is_flat(cells) && known.insert(from_first(cells)) {
                joined.triangles.push(cells);
            }
        }
        joined.cells.shrink_to_fit();
        joined.triangles.shrink_to_fit();
        joined
    }

    /// Adds a corner to its cell, and returns the number of that.
    fn add(&mut self, numbers: &mut HashMap<IVec3, u32, Quick>, place: Vec3, cell: f32) -> u32 {
        let key = (place / cell).floor().as_ivec3();
        let next = self.cells.len() as u32;
        let number = *numbers.entry(key).or_insert(next);
        if number == next {
            self.cells.push((key, Vec3::ZERO, 0.0));
        }
        let (_, sum, count) = &mut self.cells[number as usize];
        *sum += place;
        *count += 1.0;
        number
    }

    /// The triangles of all `parts`, with each corner at the average of its cell in these alone.
    pub fn together<'a>(parts: impl Iterator<Item = &'a Self> + Clone) -> Vec<[Vec3; 3]> {
        let mut sums: HashMap<IVec3, (Vec3, f32), Quick> = HashMap::default();
        for (key, sum, count) in parts.clone().flat_map(|part| &part.cells) {
            let all = sums.entry(*key).or_default();
            all.0 += *sum;
            all.1 += count;
        }
        let average = |key| {
            let (sum, count) = sums[&key];
            sum / count
        };
        let mut known = HashSet::<_, Quick>::default();
        let mut is_new =
            |keys: &[IVec3; 3]| known.insert(from_first(keys.map(<(i32, i32, i32)>::from)));
        let keys = parts.flat_map(Self::keys).filter(|keys| is_new(keys));
        keys.map(|keys| keys.map(average)).collect()
    }

    /// The places in the grid of the cells of each triangle.
    fn keys(&self) -> impl Iterator<Item = [IVec3; 3]> + '_ {
        let key = |cell: u32| self.cells[cell as usize].0;
        self.triangles.iter().map(move |cells| cells.map(key))
    }

    pub fn len(&self) -> usize {
        self.triangles.len()
    }
}

fn is_flat(cells: [u32; 3]) -> bool {
    cells[0] == cells[1] || cells[1] == cells[2] || cells[2] == cells[0]
}

/// The same triangle can come from several, and begins with any corner.
fn from_first<T: Copy + Ord>(mut key: [T; 3]) -> (T, T, T) {
    let first = (0..3).min_by_key(|i| key[*i]).unwrap_or(0);
    key.rotate_left(first);
    key.into()
}

/// The parts of the simplified copy of a mesh that come from each of its pieces.
#[derive(Debug)]
pub struct ProxyPieces {
    /// The pieces, on each level.
    levels: Vec<Vec<Joined>>,
    bounds: Vec<Bounds>,
}

impl ProxyPieces {
    /// Of a mesh whose levels have cells of these sizes. The triangles are in the order of
    /// `chunks`.
    pub(super) fn new(
        triangles: &[[u32; 3]],
        position: impl Fn(&u32) -> Vec3 + Copy,
        chunks: &[MeshChunk],
        cells: &[f32],
    ) -> Self {
        let of_chunk = |chunk: &MeshChunk, cell| {
            let (start, end) = (chunk.indices.start / 3, chunk.indices.end / 3);
            Joined::new(&triangles[start as usize..end as usize], position, cell)
        };
        let level = |cell: &f32| chunks.iter().map(|chunk| of_chunk(chunk, *cell)).collect();
        Self {
            levels: cells.iter().map(level).collect(),
            bounds: chunks.iter().map(|chunk| chunk.bounds).collect(),
        }
    }

    /// The simplified copy of the pieces for whose number `is_in` is true. No corner of it has
    /// anything of another piece.
    #[must_use]
    pub fn only(&self, is_in: impl Fn(usize) -> bool) -> ProxyMesh {
        let level = |pieces: &Vec<Joined>| {
            let pieces = pieces.iter().enumerate();
            Joined::together(pieces.filter(|(i, _)| is_in(*i)).map(|(_, piece)| piece))
        };
        let boxes = self.bounds.iter().enumerate();
        let corners = boxes
            .filter(|(i, _)| is_in(*i))
            .flat_map(|(_, bounds)| bounds.corners());
        ProxyMesh {
            levels: self.levels.iter().map(level).collect(),
            bounds: Bounds::around(corners),
        }
    }
}

#[cfg(test)]
mod tests;
