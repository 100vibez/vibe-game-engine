//! Where two levels of the ground end at one line and only a third goes on (REQ-RND-161,
//! criterion 2): the finest piece meets one that is two levels wider.

use std::collections::{BTreeMap, BTreeSet};

use super::{borders, eyes, side_of};
use crate::terrain::{pieces, pieces_of_ring, Detail, Piece, TerrainTiles, TileOnGpu};

/// The line at which the two finer levels end, in posts of the finest level: x = 128 m.
const LINE: i32 = 512;

/// Tiles of 128 cells with posts 0.25 m, 1 m and 4 m apart from the origin of the world.
/// The tile (3, 0) of the finest posts and the tile (0, 0) of the 1 m posts both end at
/// x = 128 m, where only the 4 m posts go on.
fn ending_together() -> TerrainTiles {
    let tile = TileOnGpu {
        layer: 0,
        low: -8.0,
        high: 8.0,
    };
    let level = |at: [i32; 2]| BTreeMap::from([(at, tile)]);
    TerrainTiles {
        origin: [0.0; 2],
        spacing: 0.25,
        tile_cells: 128,
        levels: vec![level([3, 0]), level([0, 0]), level([0, 0])],
    }
}

/// A detail with which no post is moved between two spacings, as in a map of the sun.
fn unmoved(grid: u32) -> Detail {
    Detail { grid, reach: 1e6 }
}

/// The places along the line, from z = 0 to z = 32 m, at which the pieces on one side of it
/// have a corner: by their z in posts of the finest level. `beyond`: the side of the 4 m
/// posts.
fn posts_at_the_line(
    of: (&TerrainTiles, Detail),
    drawn: &[Piece],
    eye: [f32; 2],
    beyond: bool,
) -> BTreeSet<i32> {
    let grid = of.1.used(of.0).0 as u32;
    let mut posts = BTreeSet::new();
    for piece in drawn {
        let side = (piece.cells(grid) as i32) << piece.ring;
        // The side of highest x of a piece before the line, of lowest x of one beyond it.
        let (first, which) = if beyond { (LINE, 2) } else { (LINE - side, 3) };
        if piece.post[0] != first {
            continue;
        }
        let on_the_line = side_of(of, piece, eye, which);
        for [x, _, z] in on_the_line
            .into_iter()
            .filter(|at| (0.0..=32.0).contains(&at[2]))
        {
            assert_eq!(x, 128.0, "{piece:?}");
            posts.insert((z / of.0.spacing).round() as i32);
        }
    }
    posts
}

#[test]
fn req_rnd_161_a_level_that_ends_with_the_next_has_the_posts_of_the_level_beyond() {
    let tiles = ending_together();
    let every_4_m: BTreeSet<i32> = (0..=8).map(|post| post * 16).collect();
    for grid in [16, 32, 64] {
        // The eye over the 4 m posts, 4 m from the line.
        let (detail, eye) = (Detail { grid, reach: 0.0 }, [132.0, 18.0]);
        let drawn = pieces(&tiles, detail, eye, |_, _| true);
        let before = posts_at_the_line((&tiles, detail), &drawn, eye, false);
        let beyond = posts_at_the_line((&tiles, detail), &drawn, eye, true);
        assert_eq!(beyond, every_4_m, "{grid} cells, beyond the line");
        assert_eq!(before, beyond, "{grid} cells, for the eye");
        // In the maps of the sun, at the finest posts and at every second of them.
        for ring in [0, 1] {
            let drawn = pieces_of_ring(&tiles, detail, ring, |_, _| true);
            let of = (&tiles, unmoved(grid));
            let before = posts_at_the_line(of, &drawn, eye, false);
            let beyond = posts_at_the_line(of, &drawn, eye, true);
            assert_eq!(beyond, every_4_m, "{grid} cells, ring {ring}, beyond");
            assert_eq!(before, beyond, "{grid} cells, in a map of ring {ring}");
        }
    }
}

#[test]
fn req_rnd_161_pieces_have_one_border_where_two_levels_end_at_one_line() {
    let tiles = ending_together();
    for grid in [16, 32, 64] {
        let detail = Detail { grid, reach: 0.0 };
        let mut met = [0_u32; 3];
        // Eyes up to 32 m from the place where the line meets the finest tile.
        for eye in eyes().take(12) {
            let eye = [128.0 + eye[0] * 0.25, 16.0 + eye[1] * 0.25];
            let drawn = pieces(&tiles, detail, eye, |_, _| true);
            borders((&tiles, detail), &drawn, eye, &mut met);
        }
        // Borders between spacings two and more rings apart were met.
        assert!(met[2] > 100, "{grid} cells: {met:?}");
        for ring in 0..4 {
            let drawn = pieces_of_ring(&tiles, detail, ring, |_, _| true);
            borders((&tiles, unmoved(grid)), &drawn, [0.0; 2], &mut met);
        }
    }
}
