# REQ-RND-058: A layer of a tile map is drawn in blocks, and a changed tile makes only its block again

| Field | Value |
|---|---|
| ID | REQ-RND-058 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | ADR-0014, capability "Tile maps", decision 5; issue #630; ADR-0081 |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

An entity with a `TileLayer` SHALL show the tiles of its file, each a cell of its sheet, in a grid that starts at the entity, sorted with the sprites by depth. The renderer SHALL draw the layer in blocks of 16 × 16 tiles, draw only the blocks that the camera sees, and send again only the block of a tile that the game changed.

## Rationale

The tiles of a level are the largest part of what a 2D game draws: a map of 256 × 256 tiles has 65,536 of them. Rows made again in each frame, or one entity for each tile, cost time in every frame for a picture that rarely changes. Blocks are made once and kept on the GPU, and a game that digs or opens a door changes one block.

## Acceptance criteria

1. The tile in column *c* and row *r* fills the rectangle from (*c* · *w*, -*r* · *h*) to ((*c* + 1) · *w*, -(*r* + 1) · *h*) of the layer, where `tile_size` is [*w*, *h*], and the transform of the entity places, turns and scales the whole layer. The cell is stretched to fill the tile, and its colour is multiplied by `color`. A layer that is not `visible` is not drawn.
2. A tile with `x` is mirrored left to right, with `y` top to bottom, and with `r` turned a quarter to the left, after the mirrors.
3. Blocks and sprites are drawn from far to near: a sprite between two layers is drawn between them, and at the same depth the later entity is in front.
4. `TileLayer::set_tile` changes a tile from the next frame on. The frame sends the rows of that block only (256 × 68 bytes), into the buffer that the block has when the number of tiles is the same, and makes nothing new on the GPU. The file and other layers that show it do not change.
5. Each block that the camera sees is one draw call; a block outside the view is not drawn. A frame after the first in which nothing changed sends nothing for the layer.
6. A layer whose tiles or sheet are not loaded, or whose picture is read or made into a texture, is not drawn. A layer whose picture failed is drawn white. A tile whose cell the sheet does not have is left out, and a `tile_size` or transform that is not a finite size draws nothing; each with one warning for the layer.
7. A world without a visible layer whose tiles and sheet are loaded has the same counts of the GPU (draw calls, triangles, uploads, buffers, textures, bind groups, pipelines) as one without layers. The counts of the 3D scenes in `tools/benchmark/counts.json` do not change.
8. On one development machine (a desktop GPU, the test build of the workspace, a picture of 480 × 270 pixels), a map of 256 × 256 tiles in a view of 50 blocks takes 0.33 ms for a still frame, 0.36 ms with one changed tile in each frame, and 0.24 ms without the map. The first frame, which reads the file, takes 12 ms. The whole map in view (258 draw calls) takes 0.64 ms. ADR-0081 has the table for blocks of 8, 16, 32 and 64.

## Verification

Unit tests are in `crates/vibe-engine/src/render/tiles/tests.rs` and `crates/vibe-engine/src/tile_layer/tests.rs`. Picture tests are in `crates/vibe-engine/tests/render_features/sprites/tiles.rs`, and the counts in `tile_cost.rs` beside it, on the GPU of the machine.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_058_a_tile_fills_its_place_below_and_right_of_the_entity`, `req_rnd_058_a_layer_shows_its_tiles_below_and_right_of_its_entity` |
| 2 | `req_rnd_058_a_tile_is_mirrored_and_turned_in_its_place`, `req_rnd_058_a_tile_is_mirrored_and_turned` |
| 3 | `req_rnd_058_a_block_is_drawn_between_the_sprites_by_its_depth`, `req_rnd_058_layers_and_sprites_are_drawn_in_the_order_of_their_depth` |
| 4 | `req_rnd_058_a_tile_that_the_game_sets_is_read_in_place_of_that_of_the_file`, `req_rnd_058_a_change_shares_nothing_with_a_copy_that_was_read_before`, `req_rnd_058_only_the_places_whose_tile_changed_count`, `req_rnd_058_the_tiles_that_the_game_set_are_made_and_a_cell_outside_the_sheet_is_left_out`, `req_rnd_058_a_block_is_one_draw_call_and_a_changed_tile_sends_its_block_only` |
| 5 | `req_rnd_058_a_block_outside_the_view_is_not_seen`, `req_rnd_058_only_the_blocks_in_the_view_are_drawn`, `req_rnd_058_a_block_is_one_draw_call_and_a_changed_tile_sends_its_block_only` |
| 6 | `req_rnd_058_a_layer_waits_for_its_picture_and_is_white_when_it_failed`, `req_rnd_058_a_picture_that_failed_shows_white_and_a_missing_map_shows_nothing`, `req_rnd_058_a_cell_that_the_sheet_does_not_have_is_left_out`, `req_rnd_058_a_layer_with_numbers_that_mean_nothing_is_not_drawn` |
| 7 | `req_rnd_058_a_world_without_a_layer_has_no_work_for_it`; `vibe-benchmark counts --check tools/benchmark/counts.json` |
| 8 | `time_of_a_large_map` (ignored; a measurement) |

## Notes

The rule for pictures that are not there is that of PR #805 for sprites, which was open when this was written. A layer that moves makes all its blocks again (ADR-0081, "Cost"). The ground of `examples/sprite-game` is a layer.
