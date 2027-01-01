//! The finest ring that the picture can have in a place, by which a map of the sun knows
//! where it shows the ground with the same posts (REQ-RND-161, criterion 7).

use super::{tiles, DETAIL};
use crate::terrain::{pieces, pieces_of_ring};

/// For each piece of a map, the finest ring that is drawn in its square when the eye is over the
/// middle of it or of one of its quarters is not finer than what the terrain says, and is that
/// one where the level of the piece has no finer one under it.
#[test]
fn req_rnd_161_the_picture_has_no_finer_ring_in_a_piece_than_the_terrain_says() {
    let tiles = tiles();
    let (mut ends, mut finer) = (0, 0);
    for ring in 0..4 {
        for piece in pieces_of_ring(&tiles, DETAIL, ring, |_, _| true) {
            let side = (piece.cells(DETAIL.grid) as i32) << piece.ring;
            let said = tiles.finest_ring_in(piece.post, side, piece.level);
            let quarters = [[1, 1], [1, 3], [3, 1], [3, 3], [2, 2]];
            let eyes = quarters.map(|[x, z]| {
                tiles.place([piece.post[0] + side * x / 4, piece.post[1] + side * z / 4])
            });
            let drawn = eyes
                .iter()
                .flat_map(|eye| pieces(&tiles, DETAIL, *eye, |_, _| true));
            let inside = drawn.filter(|drawn| {
                let wide = (drawn.cells(DETAIL.grid) as i32) << drawn.ring;
                let meets = |axis: usize| {
                    drawn.post[axis] < piece.post[axis] + side
                        && piece.post[axis] < drawn.post[axis] + wide
                };
                meets(0) && meets(1)
            });
            let least = inside.map(|drawn| drawn.ring).min().expect("ground there");
            assert_eq!(least, said, "{piece:?}");
            if piece.level > 0 {
                *(if said == 0 { &mut finer } else { &mut ends }) += 1;
            }
        }
    }
    assert!(
        ends > 10 && finer > 10,
        "{ends} without finer posts, {finer} with them"
    );
}
