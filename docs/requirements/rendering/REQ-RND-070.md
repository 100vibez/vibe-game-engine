# REQ-RND-070: Sprites and tile layers can follow the camera by a part, for depth in 2D

| Field | Value |
|---|---|
| ID | REQ-RND-070 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #849; ADR-0014, example 1 ("layers that move at other speeds, for the feeling of depth"); ADR-0109 |
| Crates | `vibe-engine`, `vibe-renderer`, `vibe-editor` |

## Requirement

The sprites and the tile layers of an entity with the component `Parallax`, and of all entities under it, SHALL be drawn moved by `(1 - factor)` times the place of the camera that the frame is drawn from, along the right and the up of that camera, in the same frame in which the camera is there.

## Rationale

A 2D level has layers far behind it that go by slower than the level, and sometimes layers in front that go by faster. With a camera without perspective the depth of a layer gives no such effect, and a game that moves such layers in a system of its own is a frame late or depends on the order of its systems. The tiles of a layer are kept on the GPU (REQ-RND-065), so the move must not make them again in every frame.

## Acceptance criteria

1. With the camera at (*x*, *y*) along its right and up, a sprite or a tile layer under a `Parallax` with `factor` [*a*, *b*] is drawn moved by ((1 − *a*) · *x*, (1 − *b*) · *y*). At 1 it is drawn as without the component, at 0 it stays at the same place of the screen, above 1 it goes by faster than the world. The transforms do not change.
2. The component counts for its entity and all entities under it, down to an entity with a component of its own.
3. The move is along the right and the up of the camera, also for a turned camera and for a camera with perspective. A move of the camera along its view moves no layer.
4. The place of the camera is that of the same frame, after all systems of the frame have run: a system that moves the camera in `Update` moves the layers in the picture of that frame, and a camera on a body is followed where it is drawn between two steps of physics.
5. A tile layer keeps its blocks: a frame in which only the camera moves sends no rows of the layer, only the moves of the frame (at most 256 bytes for the layer and as many for the things that do not move), and makes nothing on the GPU. The blocks that are drawn are those that the camera sees where the layer is drawn.
6. With a `PixelArtView`, the move is a whole number of pixels of the art, rounded as the place of the camera is. Each pixel of the art of a sprite or a tile layer that follows the camera, at 0, at 0.5 or at any other factor, is a square of whole pixels of the screen with the bytes of its file, at every size of the window and place of the camera.
7. With temporal anti-aliasing, a layer that follows the camera leaves no trail: motion vectors use its move of the frame before.
8. A factor that is not finite counts as 1, with one warning for the entity.
9. A camera that a program gives to `SceneRenderer`, as the viewport of the editor does, moves no layer, and neither does a frame without a camera.
10. The component can be in a scene file, with a field that is left out taking its default (0.5 and 0.5), and can be added in the Inspector of the editor.
11. A world without the component has the same counts of the GPU as before; the counts of the 3D scenes in `tools/benchmark/counts.json` and the pictures of the tests of sprites and tile layers do not change. On one development machine (a desktop GPU, the test build, a view of 480 × 270 pixels), a map of 256 × 256 tiles that follows a moving camera takes 0.36 ms for a frame, as in the world, and 1,000 sprites that follow it 0.50 ms in place of 0.37 ms (ADR-0109 has the table).

## Verification

Unit tests without a GPU in `crates/vibe-engine/src/render/extraction/parallax/tests.rs` ("unit"), and pictures and counts on the GPU of the machine in `crates/vibe-engine/tests/render_features/sprites/parallax.rs`, `parallax_cost.rs` and `pixel_art/parallax.rs` ("picture").

| Criterion | How |
|---|---|
| 1 | Unit: `req_rnd_070_a_layer_is_moved_by_a_part_of_the_place_of_the_camera`. Picture: `req_rnd_070_a_layer_is_drawn_where_the_camera_sees_it`, with and without perspective |
| 2 | Unit: `req_rnd_070_everything_under_the_entity_follows_down_to_a_layer_of_its_own`. Picture: the layers of the picture test of criterion 1 are children |
| 3 | Unit: `req_rnd_070_the_shift_goes_along_the_right_and_the_up_of_the_camera`. Picture: the test of criterion 1 with perspective |
| 4 | Unit: `req_rnd_070_the_layer_follows_the_camera_of_the_same_frame`, `req_rnd_070_a_camera_on_a_body_is_followed_where_it_is_drawn` |
| 5 | Picture: `req_rnd_070_a_camera_that_moves_sends_no_rows_of_a_tile_layer`, `req_rnd_070_the_blocks_seen_are_those_where_the_layer_is_drawn`. Unit: `req_rnd_070_runs_with_the_same_shift_share_its_place_and_none_is_first` in `crates/vibe-renderer/src/pass/sprite_pass/shifts.rs` |
| 6 | Picture: `req_rnd_070_a_layer_of_pixel_art_is_drawn_in_whole_pixels_at_any_factor` compares every byte at eight sizes, five places of the camera and three factors, for a sprite and a tile layer. Unit: `req_rnd_070_with_pixel_art_the_shift_is_whole_pixels_of_the_art` |
| 7 | Picture: `req_rnd_070_a_layer_fixed_to_the_screen_leaves_no_trail`, with and without perspective |
| 8 | Unit: `req_rnd_070_a_factor_that_means_nothing_moves_nothing` |
| 9 | Unit: `req_rnd_070_a_camera_of_the_caller_moves_no_layer` |
| 10 | `req_editor_067_every_added_component_is_read_by_a_game` in `crates/vibe-editor/tests/inspector_components.rs`; the writers of `crates/vibe-engine/tests/both_ways/mod.rs` |
| 11 | `vibe-benchmark counts --check tools/benchmark/counts.json`; `scripts/same_pictures.sh` against `develop`; the counts tests of REQ-RND-045 and REQ-RND-065; `time_of_layers_that_follow_the_camera` (ignored; a measurement) |

## Notes

The design, and the names that it leaves to the maintainer, are in [ADR-0109](../../decisions/ADR-0109-layers-that-follow-the-camera.md). `examples/platformer` draws its clouds at half the speed of the level; `the_pictures_of_a_walk_through_the_level` in its `tests/play/picture.rs` finds a cloud at the place that the move gives, at the start and at the right edge of the level.

Models, texts in the world and lights under the component do not move.
