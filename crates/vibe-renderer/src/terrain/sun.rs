//! The pieces of a map of the sun, each with what the picture can have in its place.

use super::pieces::Piece;
use super::tiles::TerrainTiles;

/// The pieces of a map, each with the finest ring that the picture can have in all of it
/// ([`TerrainTiles::finest_ring_in`]).
///
/// A piece with the posts of its level that lies partly under finer tiles is given as its quarters:
/// it is at most half a tile wide, so a quarter has one finer tile over all of it or none. Each
/// quarter has corners of its own, also on the line between two: the map has the ground deeper in
/// the one and where it lies in the other, and nothing between. In a ring with wider posts than
/// those of its level a piece stays whole: no ring that the terrain can have there is as wide as
/// that of the map.
pub(super) fn by_finest_ring<'a>(
    tiles: &'a TerrainTiles,
    grid: u32,
    pieces: &'a [Piece],
) -> impl Iterator<Item = (Piece, u32)> + 'a {
    let with_finest = move |piece: Piece| {
        let side = (piece.cells(grid) as i32) << piece.ring;
        let finest = tiles.finest_ring_in(piece.post, side, piece.level);
        (piece, finest)
    };
    pieces.iter().flat_map(move |piece| {
        let has_its_level = piece.level > 0 && piece.ring == 2 * piece.level;
        let can_split = has_its_level && !piece.quarter;
        let quarters = can_split.then(|| piece.quarters(grid).map(with_finest));
        let mixed = quarters.filter(|all| all.iter().any(|(_, ring)| *ring != all[0].1));
        let whole = mixed.is_none().then(|| with_finest(*piece));
        whole.into_iter().chain(mixed.into_iter().flatten())
    })
}
