//! The finest ring that the picture can have in a place, by which a map of the sun knows
//! where it shows the ground with the same posts (REQ-RND-161, criterion 7).

use super::{tiles, DETAIL};
use crate::terrain::{pieces, pieces_of_ring, Piece, TerrainTiles};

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
    let of_ring = |ring| pieces_of_ring(&tiles, DETAIL, ring, |_, _| true);
    let (mut ends, mut finer) = (0, 0);
    for piece in (0..4).flat_map(of_ring) {
        let said = tiles.finest_ring_in(piece.post, side(&piece), piece.level);
        assert_eq!(drawn_in(&tiles, &piece), said, "{piece:?}");
        ends += u32::from(piece.level > 0 && said > 0);
        finer += u32::from(piece.level > 0 && said == 0);
    }
    assert!(
        ends > 10 && finer > 10,
        "{ends} without finer posts, {finer} with them"
    );
}
