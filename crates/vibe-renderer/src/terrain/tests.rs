//! Tests of the pieces of the ground (REQ-RND-161): they cover the ground once, and two
//! pieces that meet have one border.

use std::collections::HashMap;

use glam::Vec3;

use super::{corner, pieces, Detail, Piece, TerrainTiles, TileOnGpu, STEP};

mod crest;
mod ends;
mod finest;
mod on_gpu;
mod posts;

const CELLS: i32 = 16;
const DETAIL: Detail = Detail {
    grid: 8,
    reach: 0.0,
};

/// Three by three coarse tiles of 4 m posts from the origin, and fine tiles of 1 m posts
/// over a part of them that has an inner corner.
fn tiles() -> TerrainTiles {
    tiles_of(CELLS)
}

/// The same ground with another number of cells along a tile, and as wide.
fn tiles_of(cells: i32) -> TerrainTiles {
    let tile = TileOnGpu {
        layer: 0,
        low: -8.0,
        high: 8.0,
    };
    let coarse = (0..9).map(|n| ([n % 3 - 1, n / 3 - 1], tile));
    let fine = (0..144).map(|n| [n % 12 - 4, n / 12 - 4]);
    let fine = fine.filter(|at| at[0] < 3 && at[1] < 5 && !(at[0] < -1 && at[1] > 1));
    TerrainTiles {
        origin: [3.0, -7.0],
        spacing: CELLS as f32 / cells as f32,
        tile_cells: cells as u32,
        levels: vec![fine.map(|at| (at, tile)).collect(), coarse.collect()],
    }
}

/// A height for every post of the finest level, in metres. A coarse post is the fine post
/// at its place. The fine posts on the outer border of the fine tiles do NOT lie on the
/// line between the coarse posts beside them: the pieces must not need that.
fn height(_: &TerrainTiles, post: [i32; 2]) -> f32 {
    let (x, z) = (post[0] as f32, post[1] as f32);
    (x * 0.37).sin() * 2.0 + (z * 0.23 + x * 0.11).cos() * 3.0 + (x * z * 0.01).sin()
}

fn drawn(tiles: &TerrainTiles, eye: [f32; 2]) -> Vec<Piece> {
    pieces(tiles, DETAIL, eye, |_, _| true)
}

/// How often each square of `unit` posts of the three by three coarse tiles is drawn.
fn cover(tiles: &TerrainTiles, grid: u32, drawn: &[Piece], unit: i32) -> Vec<u8> {
    let tile = tiles.tile_cells as i32 * STEP;
    let across = (3 * tile / unit) as usize;
    let mut times = vec![0_u8; across * across];
    for piece in drawn {
        let side = ((piece.cells(grid) as i32) << piece.ring) / unit;
        let first = [0, 1].map(|axis| (piece.post[axis] + tile) / unit);
        for square in 0..side * side {
            let at = [first[0] + square % side, first[1] + square / side];
            times[at[1] as usize * across + at[0] as usize] += 1;
        }
    }
    times
}

/// Eyes over and around the ground, the same in every run.
fn eyes() -> impl Iterator<Item = [f32; 2]> {
    let mut state = 0x2545_F491_u32;
    let mut next = move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / (1_u32 << 24) as f32
    };
    (0..200).map(move |_| [next() * 240.0 - 110.0, next() * 240.0 - 110.0])
}

#[test]
fn req_rnd_161_the_pieces_cover_the_ground_once_whatever_the_eye() {
    let tiles = tiles();
    for eye in eyes() {
        // Squares of two posts: no piece is smaller than four.
        let times = cover(&tiles, DETAIL.grid, &drawn(&tiles, eye), 2);
        assert!(
            times.iter().all(|times| *times <= 1),
            "eye {eye:?}: a square is drawn twice"
        );
        assert!(
            times.iter().all(|times| *times == 1),
            "eye {eye:?}: a part of the ground is not drawn"
        );
    }
}

#[test]
fn req_rnd_161_near_the_eye_the_finest_posts_are_drawn_and_far_from_it_wider_ones() {
    let tiles = tiles();
    let eye = tiles.place([8, 8]);
    let drawn = drawn(&tiles, eye);
    let at = |post: [i32; 2]| {
        let holds = |piece: &&Piece| {
            let side = (piece.cells(DETAIL.grid) as i32) << piece.ring;
            (0..2).all(|axis| (piece.post[axis]..piece.post[axis] + side).contains(&post[axis]))
        };
        drawn.iter().find(holds).expect("a piece at the post").ring
    };
    assert_eq!(at([8, 8]), 0, "under the eye");
    assert!(at([8, 40]) >= 1, "32 m away");
    // Where the terrain has no fine tile, the posts of the coarse level are the finest.
    assert!(drawn.iter().all(|piece| piece.ring >= 2 * piece.level));
    let coarse = drawn.iter().filter(|piece| piece.level == 1);
    assert!(coarse.clone().count() > 0 && coarse.clone().all(|piece| piece.ring >= 2));
    let far = tiles.place([-200, -200]);
    let from_far = pieces(&tiles, DETAIL, far, |_, _| true);
    assert_eq!(
        from_far.len(),
        9,
        "from far away every coarse tile is one piece"
    );
    // What cannot be seen is not drawn.
    let none = pieces(&tiles, DETAIL, eye, |_, _| false);
    assert!(none.is_empty());
}

/// Every corner of every piece as it is drawn from an eye, by the square metre of the plan
/// that it lies in.
fn corners(tiles: &TerrainTiles, eye: [f32; 2]) -> HashMap<[i32; 2], Vec<Vec3>> {
    let read = |level: u32, tile: [i32; 2], inside: [u32; 2]| {
        let size = tiles.tile_posts(level as usize);
        let stride = 1 << (2 * level);
        let post = [0, 1].map(|axis| tile[axis] * size + inside[axis] as i32 * stride);
        height(tiles, post)
    };
    let mut all: HashMap<[i32; 2], Vec<Vec3>> = HashMap::new();
    for piece in drawn(tiles, eye) {
        let cells = piece.cells(DETAIL.grid);
        for index in (0..=cells).flat_map(|z| (0..=cells).map(move |x| [x, z])) {
            let at = Vec3::from(corner(tiles, DETAIL, &piece, index, eye, read));
            let square = [at.x.floor() as i32, at.z.floor() as i32];
            all.entry(square).or_default().push(at);
        }
    }
    all
}

/// The furthest that a corner of `one` is from the nearest corner of `other`.
fn furthest(one: &HashMap<[i32; 2], Vec<Vec3>>, other: &HashMap<[i32; 2], Vec<Vec3>>) -> f32 {
    let nearest = |at: Vec3, [x, z]: [i32; 2]| {
        let around = (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| [x + dx, z + dz]));
        let near = around.filter_map(|square| other.get(&square)).flatten();
        near.map(|to| to.distance(at)).fold(f32::MAX, f32::min)
    };
    let each = one
        .iter()
        .flat_map(|(square, corners)| corners.iter().map(move |at| nearest(*at, *square)));
    each.fold(0.0, f32::max)
}

#[test]
fn req_rnd_161_no_corner_moves_by_a_step_when_the_eye_moves() {
    let tiles = tiles();
    // The eye goes 60 m across the fine tiles and over their end, 80 mm at a time. A
    // corner slides onto the post before it over 15 % of the reach of its ring, which is
    // 2.4 m for the finest ring here, and the posts are 1 m apart: so it moves less than
    // the eye does, were the ground level. The heights of the test are up to 3 m a metre
    // steep.
    const PACE: f32 = 0.08;
    let eye = |pace: u32| [-20.0 + pace as f32 * PACE, 3.0 + pace as f32 * PACE * 0.3];
    let mut before = corners(&tiles, eye(0));
    let mut most = 0.0_f32;
    for pace in 1..750 {
        let now = corners(&tiles, eye(pace));
        most = most
            .max(furthest(&before, &now))
            .max(furthest(&now, &before));
        before = now;
    }
    assert!(
        most < PACE * 2.0,
        "a corner moved {most} m while the eye moved {PACE} m"
    );
    assert!(most > 0.0, "no corner moved at all");
}

/// The corners along one side of a piece as they are drawn, in the order of the side.
fn side_of(
    (tiles, detail): (&TerrainTiles, Detail),
    piece: &Piece,
    eye: [f32; 2],
    side: usize,
) -> Vec<[f32; 3]> {
    let cells = piece.cells(detail.used(tiles).0 as u32);
    let read = |level: u32, tile: [i32; 2], inside: [u32; 2]| {
        let size = tiles.tile_posts(level as usize);
        let stride = 1 << (2 * level);
        let post = [0, 1].map(|axis| tile[axis] * size + inside[axis] as i32 * stride);
        height(tiles, post)
    };
    let index = |along: u32| match side {
        0 => [along, 0],
        1 => [along, cells],
        2 => [0, along],
        _ => [cells, along],
    };
    (0..=cells)
        .map(|along| corner(tiles, detail, piece, index(along), eye, read))
        .collect()
}

/// How far a point is from a line of points that runs along `axis` (0 = x, 2 = z), or
/// nothing where the line does not reach the point.
fn off_the_line(line: &[[f32; 3]], point: [f32; 3], axis: usize) -> Option<f32> {
    let across = 2 - axis;
    if (line[0][across] - point[across]).abs() > 1e-3 {
        return None;
    }
    // Only a pair that holds the point: a side is not read beyond its end, where a corner of
    // the next piece that has almost slid onto the common corner is another height.
    let pair = line.windows(2).find(|pair| {
        let (low, high) = (
            pair[0][axis].min(pair[1][axis]),
            pair[0][axis].max(pair[1][axis]),
        );
        high > low && (low..=high).contains(&point[axis])
    })?;
    let part = (point[axis] - pair[0][axis]) / (pair[1][axis] - pair[0][axis]);
    let on_line = pair[0][1] + (pair[1][1] - pair[0][1]) * part;
    Some((on_line - point[1]).abs())
}

/// A side of a piece as it is drawn: the piece, the axis the side runs along (0 = x, 2 = z)
/// and its corners.
type Side<'a> = (&'a Piece, usize, Vec<[f32; 3]>);

/// Checks that the corners of a side lie on a side of another piece along the same axis,
/// where that side reaches them. `met` counts such corners by the rings between the pieces.
fn on_the_border(eye: [f32; 2], side: &Side<'_>, beside: &Side<'_>, met: &mut [u32; 3]) {
    let (piece, axis, line) = side;
    let (other, other_axis, other_line) = beside;
    if std::ptr::eq(*piece, *other) || axis != other_axis {
        return;
    }
    for point in line {
        let Some(off) = off_the_line(other_line, *point, *axis) else {
            continue;
        };
        let kind = piece.ring.abs_diff(other.ring).min(2) as usize;
        met[kind] += 1;
        assert!(
            off < 2e-4,
            "eye {eye:?}: a corner of {piece:?} is {off} m off the border of {other:?}"
        );
    }
}

/// Checks every side of every piece against every other side.
fn borders(of: (&TerrainTiles, Detail), drawn: &[Piece], eye: [f32; 2], met: &mut [u32; 3]) {
    let sides: Vec<Side<'_>> = drawn
        .iter()
        .flat_map(|piece| (0..4).map(move |side| (piece, side)))
        .map(|(piece, side)| (piece, side / 2 * 2, side_of(of, piece, eye, side)))
        .collect();
    for side in &sides {
        for other in &sides {
            on_the_border(eye, side, other, met);
        }
    }
}

#[test]
fn req_rnd_161_two_pieces_that_meet_have_one_border_whatever_their_spacings() {
    let tiles = tiles();
    let mut met = [0_u32; 3];
    for eye in eyes() {
        borders((&tiles, DETAIL), &drawn(&tiles, eye), eye, &mut met);
    }
    // Borders between equal spacings, between one ring and the next, and between spacings
    // two rings apart (only where the fine tiles end) were all met.
    assert!(met.iter().all(|times| *times > 1000), "{met:?}");
}

// REQ-RND-162, criterion 2
#[test]
fn req_rnd_162_every_level_covers_the_ground_once_and_its_pieces_have_one_border() {
    use crate::QualityTier::{High, Low, Medium, Ultra};
    // Tiles of 128 cells, so that a piece has the cells of its level.
    let tiles = tiles_of(128);
    let mut triangles = Vec::new();
    for tier in [Low, Medium, High, Ultra] {
        let detail = Detail::of(tier);
        let grid = detail.used(&tiles).0 as u32;
        assert_eq!(grid, detail.grid, "{tier:?}");
        let mut met = [0_u32; 3];
        let mut drawn_cells = 0;
        for eye in eyes().take(24) {
            let drawn = pieces(&tiles, detail, eye, |_, _| true);
            let times = cover(&tiles, grid, &drawn, 8);
            assert!(times.iter().all(|times| *times == 1), "{tier:?}, {eye:?}");
            borders((&tiles, detail), &drawn, eye, &mut met);
            drawn_cells += drawn
                .iter()
                .map(|piece| piece.cells(grid).pow(2))
                .sum::<u32>();
        }
        assert!(met.iter().all(|times| *times > 0), "{tier:?}: {met:?}");
        triangles.push(2 * drawn_cells);
    }
    // A level draws less than the one above it. Where the distance alone decides the
    // spacing, the lowest has a sixteenth of the triangles of the default; this ground is
    // small, so near its rim both draw the posts that it has, and it is an eighth or less.
    assert!(
        triangles.windows(2).all(|pair| pair[0] < pair[1]),
        "{triangles:?}"
    );
    assert!(triangles[0] * 8 <= triangles[2], "{triangles:?}");
}
