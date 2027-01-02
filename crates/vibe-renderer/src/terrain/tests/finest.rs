//! The finest ring that the picture can have in a place, by which a map of the sun knows
//! where it shows the ground with the same posts (REQ-RND-161, criterion 7).

use super::{read, tiles, DETAIL};
use crate::terrain::sun::by_finest_ring;
use crate::terrain::{corner, pieces, pieces_of_ring, Piece, TerrainTiles};

/// The length of a side of a piece, in posts of the finest level.
fn side(piece: &Piece) -> i32 {
    (piece.cells(DETAIL.grid) as i32) << piece.ring
}

/// Whether two pieces have ground in common.
fn meet(one: &Piece, other: &Piece) -> bool {
    (0..2).all(|axis| {
        one.post[axis] < other.post[axis] + side(other)
            && other.post[axis] < one.post[axis] + side(one)
    })
}

/// The finest ring that is drawn in the square of a piece when the eye is over the middle of it
/// or of one of its quarters.
fn drawn_in(tiles: &TerrainTiles, piece: &Piece) -> u32 {
    let quarters = [[1, 1], [1, 3], [3, 1], [3, 3], [2, 2]];
    let eyes = quarters.map(|[x, z]| {
        let [from_x, from_z] = piece.post;
        tiles.place([from_x + side(piece) * x / 4, from_z + side(piece) * z / 4])
    });
    let drawn = eyes
        .iter()
        .flat_map(|eye| pieces(tiles, DETAIL, *eye, |_, _| true));
    let inside = drawn.filter(|drawn| meet(drawn, piece));
    inside.map(|drawn| drawn.ring).min().expect("ground there")
}

/// What the terrain says of each piece of a map is what is drawn there when the eye is near.
#[test]
fn req_rnd_161_the_picture_has_no_finer_ring_in_a_piece_than_the_terrain_says() {
    let tiles = tiles();
    let (parts, _) = of_the_sun(&tiles);
    let (mut ends, mut finer) = (0, 0);
    for (piece, said) in parts {
        assert_eq!(drawn_in(&tiles, &piece), said, "{piece:?}");
        ends += u32::from(piece.level > 0 && said > 0);
        finer += u32::from(piece.level > 0 && said == 0);
    }
    assert!(
        ends > 10 && finer > 10,
        "{ends} without finer posts, {finer} with them"
    );
}

/// The pieces of every ring of a map, as a map of the sun has them, and how many were split.
fn of_the_sun(tiles: &TerrainTiles) -> (Vec<(Piece, u32)>, usize) {
    let of_ring = |ring| pieces_of_ring(tiles, DETAIL, ring, |_, _| true);
    let pieces: Vec<Piece> = (0..4).flat_map(of_ring).collect();
    let parts: Vec<_> = by_finest_ring(tiles, DETAIL.grid, &pieces).collect();
    let split = (parts.len() - pieces.len()) / 3;
    (parts, split)
}

/// A piece of a map with the posts of its level that says that the picture can be finer there has
/// finer posts over all of it: finer posts beside it say nothing about it (the third review of pull request 1730).
#[test]
fn req_rnd_161_a_piece_of_the_sun_has_finer_posts_over_all_of_it_or_none() {
    let tiles = tiles();
    let (parts, split) = of_the_sun(&tiles);
    let own = |piece: &Piece| piece.level > 0 && piece.ring == 2 * piece.level;
    for (piece, said) in parts.iter().filter(|(piece, _)| own(piece)) {
        let cells = (0..side(piece).pow(2)).map(|n| [n % side(piece), n / side(piece)]);
        let size = tiles.tile_cells as i32;
        let is_fine = |[x, z]: [i32; 2]| {
            let tile = [piece.post[0] + x, piece.post[1] + z].map(|at| at.div_euclid(size));
            tiles.levels[0].contains_key(&tile)
        };
        let fine = cells.filter(|cell| is_fine(*cell)).count() as i32;
        let all = if *said == 0 { side(piece).pow(2) } else { 0 };
        assert_eq!(fine, all, "{piece:?}");
    }
    assert!(
        split > 3,
        "only {split} pieces lie partly under finer tiles"
    );
}

/// The quarters of a piece have its corners where it has them.
#[test]
fn req_rnd_161_the_quarters_of_a_piece_draw_the_ground_of_the_piece() {
    let tiles = tiles();
    let place = |piece: &Piece, index| {
        let eye = [20.0, 30.0];
        corner(&tiles, DETAIL, piece, index, eye, read(&tiles))
    };
    let whole = pieces(&tiles, DETAIL, [20.0, 30.0], |_, _| true);
    let (mut count, half) = (0, DETAIL.grid / 2);
    for piece in whole.iter().filter(|piece| !piece.quarter) {
        for (number, quarter) in (0..4).zip(piece.quarters(DETAIL.grid)) {
            let first = [number % 2 * half, number / 2 * half];
            for at in (0..(half + 1).pow(2)).map(|n| [n % (half + 1), n / (half + 1)]) {
                let of_piece = [first[0] + at[0], first[1] + at[1]];
                assert_eq!(
                    place(&quarter, at),
                    place(piece, of_piece),
                    "{piece:?} {at:?}"
                );
            }
        }
        count += u32::from(piece.ends != [0; 4]);
    }
    assert!(count > 3, "only {count} pieces end at a wider level");
}
