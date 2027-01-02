//! The pieces of a map of the sun, each with what the picture can have in its place.

use super::pieces::Piece;
use super::tiles::TerrainTiles;

/// The pieces of a map, each with the finest ring that the picture can have in all of it
/// ([`TerrainTiles::finest_ring_in`]). A piece with the posts of its level that lies partly under
/// finer tiles is given as its quarters: it is at most half a tile wide, so a quarter has one finer
/// tile over all of it or none. In a ring with wider posts than its level it is all one: no ring
/// that the terrain can have there is as wide as that of the map. Each quarter has corners of its own, also on the line between two: the map has the
/// ground deeper in the one and where it lies in the other, and nothing between.
pub(super) fn by_finest_ring<'a>(
    tiles: &'a TerrainTiles,
    grid: u32,
    pieces: &'a [Piece],
) -> impl Iterator<Item = (Piece, u32)> + 'a {
    let finest = move |piece: &Piece| {
        let side = (piece.cells(grid) as i32) << piece.ring;
        tiles.finest_ring_in(piece.post, side, piece.level)
    };
    pieces.iter().flat_map(move |piece| {
        let quarters = piece
            .quarters(grid)
            .map(|quarter| (quarter, finest(&quarter)));
        let is_one = piece.quarter
            || piece.ring > 2 * piece.level
            || quarters.iter().all(|(_, ring)| *ring == quarters[0].1);
        let whole = is_one.then(|| (*piece, finest(piece)));
        let parts = (!is_one).then_some(quarters);
        whole.into_iter().chain(parts.into_iter().flatten())
    })
}
