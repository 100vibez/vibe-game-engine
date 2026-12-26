# REQ-PHYS-029: The solid tiles of a layer are colliders of the physics in 2D, made again around a tile that changes

| Field | Value |
|---|---|
| ID | REQ-PHYS-029 |
| Area | Physics |
| Priority | Medium |
| Status | Verified |
| Source | Issue #845; decision 6 of ADR-0014 ("colliders from tiles"); example 1 of ADR-0014 |
| Crates | `vibe-engine`, `vibe-physics-2d` |

## Requirement

A tile layer that a game marks solid SHALL have static colliders of `vibe-physics-2d` that cover the outline of its tiles, with no seam between two colliders along a straight stretch of the outline. When the game makes a tile empty or solid, the engine SHALL make again only the colliders next to that tile.

## Rationale

Until issue #845 a game made the colliders of its tiles itself: `examples/platformer` joined the solid tiles of each row into boxes (`blocks` in `examples/platformer/src/level.rs`, 21 boxes for 444 tiles) and made them once. Changing a tile changed the picture but not the colliders. Colliders that meet on a floor or a wall stop a box that slides over the seam: at 15 units a second a box for each tile stops it dead at the first seam ([ADR-0108](../../decisions/ADR-0108-colliders-from-tiles.md)). ADR-0108 chooses the outline in straight pieces, one collider for each line of the grid, in `vibe-engine` behind its feature `physics-2d`.

## Acceptance criteria

1. With `TileColliders` and `TileCollidersPlugin`, the colliders of a layer are the outline of its solid tiles in straight pieces, each as long as the outline goes straight on its line of the grid, and none where no tile is solid. Pieces on one line with the solid tiles on other sides are two pieces. The colliders are in the plane of the layer: its `Transform` (position, rotation and scale) and its `tile_size` place them.
2. A dynamic body over the tiles falls onto them and lies on their top; a body over a gap between tiles falls through it.
3. A box of the size of the character of `examples/platformer`, without friction, pushed over a floor of 48 tiles at 6, 15 and 30 units a second, is never slowed; one that falls along a wall of 30 tiles, pushed against it, falls as fast as one in the open.
4. A tile that the game makes empty with `TileLayer::set_tile` lets a body through from the next step, and the pieces around it change; a tile that it makes solid holds a body, and joins the pieces on its sides into one, so that a body that runs over it at 30 units a second is not slowed.
5. After a change of one tile, only the colliders of the four lines of the grid around it are new, gone or of another shape; the others keep their entities and shapes. The segments are those of a layer whose file has the changed tile. A tile that changes to another tile, solid before and after, changes no collider.
6. When the `Transform` of the layer changes, all its colliders are made again at the new place. When the layer loses `TileColliders` or is removed, its colliders are removed.
7. `ColliderShape::Segments` of `vibe-physics-2d` is one collider of several segments; with no segments it gives no collider and one warning.
8. `examples/platformer` uses `TileColliders` and has no colliders of its own for its tiles; its tests of landing, of the platform, of the pit and of the colliders of the ground pass.
9. When a game puts another grid under the handle of the tiles, also one of another size, or changes the grid in place (`Assets::get_mut`), the colliders are those of the new grid with the tiles that the game set in the layer, from the next step. Lines whose pieces are the same keep their colliders.

## Verification

Tests named `req_phys_029_*`, in the library of `vibe-engine` with the feature `physics-2d` (`crates/vibe-engine/src/tile_colliders/tests/`), so that the test job of a pull request, which builds with `--all-features`, runs them:

- Criterion 1: `outline.rs`: `req_phys_029_each_straight_stretch_of_the_outline_is_one_piece`, `req_phys_029_pieces_with_the_solid_tiles_on_other_sides_are_two`, `req_phys_029_a_grid_without_solid_tiles_has_no_outline`, and `req_phys_029_the_colliders_are_in_the_plane_of_the_layer`, which casts rays at a layer turned a quarter, scaled by 2, with tiles of 2 × 0.5.
- Criterion 2: `req_phys_029_a_body_falls_onto_the_tiles_and_lies_on_them` in `landing.rs`.
- Criterion 3: `req_phys_029_a_body_slides_over_a_floor_of_many_tiles_without_catching` and `req_phys_029_a_body_slides_down_a_wall_without_catching` in `landing.rs`. Both fail when every tile is a piece of its own.
- Criterion 4: `req_phys_029_a_tile_that_the_game_empties_lets_a_body_through` and `req_phys_029_a_tile_that_the_game_fills_holds_a_body_and_joins_the_floor` in `changes.rs`.
- Criterion 5: `req_phys_029_only_the_colliders_of_the_lines_around_a_changed_tile_are_made_again` (a grid of 64 × 64, a tile made empty and one made solid) and `req_phys_029_a_tile_that_stays_solid_makes_nothing_again` in `changes.rs`.
- Criterion 6: `req_phys_029_the_colliders_follow_the_layer` in `changes.rs`.
- Criterion 7: `req_phys_029_bodies_land_on_each_segment_and_fall_between_them` in `crates/vibe-physics-2d/src/tests/segments.rs` and `req_phys_029_no_segments_give_no_collider_and_one_warning` in `invalid_shapes.rs` of the same folder.
- Criterion 8: inspection of `examples/platformer/src/level.rs`, and the tests in `examples/platformer/tests/play/moves.rs`; `the_ground_has_the_colliders_that_the_engine_makes_from_its_tiles` counts 42 colliders with 68 pieces for its 444 solid tiles.
- Criterion 9: `req_phys_029_the_colliders_follow_the_tiles_that_a_game_puts_under_the_handle`, `req_phys_029_the_colliders_follow_the_tiles_that_a_game_changes_in_place` and `req_phys_029_a_grid_with_the_same_outline_makes_nothing_again` in `changes.rs`.

The measurement of ADR-0108 is `tile_collider_cost` in `cost.rs`, ignored unless asked for.

## Notes

Which tiles are solid: all tiles of a layer with the component (ADR-0108, decision 2). Properties of each cell of a sheet, platforms that are solid only from above, and 2D components in scene files are later steps.
