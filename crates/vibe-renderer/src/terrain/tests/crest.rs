//! A crest of the finest posts that no wider post has (REQ-RND-161, criterion 8): its piece
//! is drawn for an eye that sees nothing of the wider tile's own heights.

use glam::camera::rh::proj::directx::perspective;
use glam::camera::rh::view::look_at_mat4;
use glam::Vec3;

use super::posts;
use crate::terrain::{pieces, Detail, Piece, TerrainTiles};
use crate::Frustum;

/// Tiles of 128 cells: the tile (1, 0) of posts 0.25 m apart in the tile (0, 0) of posts
/// 1 m apart, with a height in metres for each post of the finest level. The tiles are as
/// a terrain on the GPU has them.
fn ground(height: fn([i32; 2]) -> f32) -> TerrainTiles {
    let data = posts::ground(128, &[&[[1, 0]], &[[0, 0]]], height);
    data.tiles().bounded_by_finer()
}

/// The post of the crest, at x = 48.25 m and z = 0.25 m: no post of the wider level.
const CREST: [i32; 2] = [193, 1];

/// The pieces that are drawn for an eye that stands before the ground, half a metre over
/// it, and looks up over the place of the crest: at level ground it sees none of it.
fn drawn(tiles: &TerrainTiles, grid: u32) -> Vec<Piece> {
    let eye = Vec3::new(48.25, 5.5, -0.75);
    let view = look_at_mat4(eye, Vec3::new(48.25, 8.5, 1.25), Vec3::Y);
    let projection = perspective(60_f32.to_radians(), 16.0 / 9.0, 0.1, 1000.0);
    let frustum = Frustum::from_view_proj(&(projection * view));
    let detail = Detail { grid, reach: 0.0 };
    pieces(tiles, detail, [eye.x, eye.z], |low, high| {
        frustum.intersects_aabb(low.into(), high.into())
    })
}

#[test]
fn req_rnd_161_the_piece_of_a_crest_that_no_wider_post_has_is_drawn() {
    let with_crest = ground(|post| if post == CREST { 8.0 } else { 5.0 });
    let level = ground(|_| 5.0);
    for grid in [16, 32, 64] {
        let holds = |piece: &Piece| {
            let side = (piece.cells(grid) as i32) << piece.ring;
            let inside = |axis: usize| (0..=side).contains(&(CREST[axis] - piece.post[axis]));
            piece.level == 0 && piece.ring == 0 && inside(0) && inside(1)
        };
        let drawn_of_crest = drawn(&with_crest, grid);
        assert!(
            drawn_of_crest.iter().any(holds),
            "{grid} cells: the finest posts at the crest are not drawn: {drawn_of_crest:?}"
        );
        // What cannot be seen is still not drawn.
        let drawn_of_level = drawn(&level, grid);
        assert!(
            drawn_of_level.is_empty(),
            "{grid} cells: {drawn_of_level:?}"
        );
    }
}
