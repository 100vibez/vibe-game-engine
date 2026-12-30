use std::collections::{HashMap, HashSet};

use glam::{IVec3, Vec3};

use super::super::ProxyMesh;
use crate::mesh::{split_into_chunks, MeshChunk};
use crate::vertex::Vertex;

/// Two sheets beside each other, the second one half a metre higher.
#[derive(Debug, Clone, Copy)]
struct Sheets {
    /// How wide and deep each is, in metres.
    size: f32,
    /// The cells of each from left to right, and those from front to back.
    columns: [u32; 2],
    rows: u32,
    /// How far every other row of corners is above the rest.
    waves: f32,
    /// Where the first one begins.
    origin: f32,
}

impl Sheets {
    fn mesh(self) -> (Vec<Vertex>, Vec<u32>) {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        let gap = self.size * 0.0026;
        for (sheet, columns) in (0_u8..).zip(self.columns) {
            let (first, side) = (vertices.len() as u32, columns + 1);
            let left = self.origin + f32::from(sheet) * (self.size + gap);
            let part = |at: u32, of: u32| self.size * at as f32 / of as f32;
            vertices.extend((0..side * (self.rows + 1)).map(|place| {
                let (column, row) = (place % side, place / side);
                let y = 0.5 * f32::from(sheet) + self.waves * (row % 2) as f32;
                Vertex {
                    position: [left + part(column, columns), y, part(row, self.rows)],
                    normal: [0.0, 1.0, 0.0],
                    uv: [0.0; 2],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                }
            }));
            indices.extend((0..columns * self.rows).flat_map(|cell| {
                let corner = first + cell / columns * side + cell % columns;
                let below = corner + side;
                [corner, below, corner + 1, corner + 1, below, below + 1]
            }));
        }
        (vertices, indices)
    }
}

/// The copy as the rule says it: nothing is read but the triangles of the pieces that are in it.
fn by_the_rule(
    vertices: &[Vertex],
    indices: &[u32],
    chunks: &[&MeshChunk],
    cell: f32,
) -> Vec<[Vec3; 3]> {
    let place = |index: &u32| Vec3::from(vertices[*index as usize].position);
    let range = |chunk: &&MeshChunk| chunk.indices.start as usize..chunk.indices.end as usize;
    let used = chunks.iter().flat_map(|chunk| &indices[range(chunk)]);
    let corners: Vec<Vec3> = used.map(place).collect();
    let cell_of = |corner: &Vec3| (*corner / cell).floor().as_ivec3();
    let mut in_cell: HashMap<IVec3, Vec<Vec3>> = HashMap::new();
    for corner in &corners {
        in_cell.entry(cell_of(corner)).or_default().push(*corner);
    }
    let average = |key: IVec3| {
        let all = &in_cell[&key];
        let sum = all
            .iter()
            .fold(glam::DVec3::ZERO, |sum, c| sum + c.as_dvec3());
        (sum / all.len() as f64).as_vec3()
    };
    let mut seen = HashSet::new();
    let triangles = corners.as_chunks::<3>().0.iter();
    let keys = triangles.map(|corners| corners.each_ref().map(cell_of));
    let kept = keys.filter(|[a, b, c]| {
        let turns = [[*a, *b, *c], [*b, *c, *a], [*c, *a, *b]];
        a != b
            && b != c
            && c != a
            && !turns.iter().any(|t| seen.contains(t))
            && seen.insert(turns[0])
    });
    kept.map(|keys| keys.map(average)).collect()
}

/// Numbers by chance (xorshift, Marsaglia 2003), the same in every run.
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// Compares the copy of the pieces that `is_in` names with the one of the rule, on every level.
fn follows_the_rule(sheets: Sheets, seed: u64) {
    let (vertices, indices) = sheets.mesh();
    let mut sorted = indices.clone();
    let chunks = split_into_chunks(&vertices, &mut sorted);
    let place = |index: &u32| Vec3::from(vertices[*index as usize].position);
    let (_, cells) = ProxyMesh::with_cells(indices.as_chunks::<3>().0, place);
    let (_, pieces) = ProxyMesh::with_pieces(&vertices, &indices, (&sorted, &chunks));
    let pieces = pieces.expect("a mesh of several pieces");
    let mut chance = Chance(seed);
    let by_chance = chance.next();
    let high = |i: usize| chunks[i].bounds.center.y > 0.4;
    let some = |i: usize| by_chance >> (i % 64) & 1 == 1;
    let sets: [(&str, &dyn Fn(usize) -> bool); 4] = [
        ("the platform", &high),
        ("the water", &|i| !high(i)),
        ("by chance", &some),
        ("all", &|_| true),
    ];
    for (name, is_in) in sets {
        let case = format!("{sheets:?}, seed {seed}, {name} of {} pieces", chunks.len());
        let copy = pieces.only(is_in);
        let used: Vec<_> = (0..chunks.len())
            .filter(|i| is_in(*i))
            .map(|i| &chunks[i])
            .collect();
        for (level, cell) in cells.iter().enumerate() {
            let expected = by_the_rule(&vertices, &sorted, &used, *cell);
            let copy = &copy.levels[level];
            assert_eq!(copy.len(), expected.len(), "{case}, level {level}");
            // The sums have 24 bits, those of the rule 53.
            let far = |(a, b): (&Vec3, &Vec3)| a.distance(*b) > 2e-4 * sheets.size.max(0.5);
            let pairs = copy.iter().flatten().zip(expected.iter().flatten());
            let wrong = pairs.filter(|pair| far(*pair)).count();
            assert_eq!(wrong, 0, "{case}, level {level}");
        }
    }
}

/// The meshes of one size. Each has a seed of its own for the pieces that are taken by chance,
/// which is printed when it fails.
fn all_of_size(size: f32, mut seed: u64) {
    for (columns, rows) in [([65, 65], 65), ([150, 40], 70), ([30, 210], 150)] {
        for waves in [0.0, 0.1] {
            for origin in [0.0, -0.4937 * size, 0.525] {
                seed += 1;
                let sheets = Sheets {
                    size,
                    columns,
                    rows,
                    waves,
                    origin,
                };
                follows_the_rule(sheets, seed);
            }
        }
    }
}

// REQ-RND-163, criterion 4
#[test]
fn req_rnd_163_a_copy_of_some_pieces_has_only_their_corners_at_every_size() {
    let sizes = [1.0, 4.0, 19.0, 57.75, 330.0, 1000.0];
    std::thread::scope(|scope| {
        for (size, seed) in sizes.into_iter().zip((16_300..).step_by(100)) {
            scope.spawn(move || all_of_size(size, seed));
        }
    });
}

// The copy of all pieces is that of the whole mesh.
#[test]
fn a_copy_of_all_pieces_is_the_whole_one() {
    let sheets = Sheets {
        size: 57.75,
        columns: [65, 65],
        rows: 65,
        waves: 0.0,
        origin: 0.0,
    };
    let (vertices, indices) = sheets.mesh();
    let mut sorted = indices.clone();
    let chunks = split_into_chunks(&vertices, &mut sorted);
    let (whole, pieces) = ProxyMesh::with_pieces(&vertices, &indices, (&sorted, &chunks));
    assert_eq!(whole, ProxyMesh::new(&vertices, &indices));
    let all = pieces.expect("a mesh of several pieces").only(|_| true);
    for (all, whole) in all.levels.iter().zip(&whole.levels) {
        assert_eq!(all.len(), whole.len());
    }
}
