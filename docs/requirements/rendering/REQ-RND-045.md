# REQ-RND-045: Sprites are drawn in the order of their depth, and neighbours together

| Field | Value |
|---|---|
| ID | REQ-RND-045 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | ADR-0014, capability "Sprites"; issue #655; ADR-0038 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

Sprites SHALL be drawn from far to near by the depth of their entities along the view, with one draw call for neighbours in this order that show the same picture, or up to eight pictures together (REQ-RND-067).

## Rationale

Sprites are transparent at their edges, so the order in which they are drawn decides what is seen. A 2D game has thousands of them, most from a few sheets. One draw call for each would be most of the work of the frame.

## Acceptance criteria

1. Of two sprites, the one that is nearer along the view is in front. At the same depth it is the later entity, in every frame. Both are so with and without perspective.
2. A solid object in front of a sprite hides it. A sprite hides no solid object and writes no depth. Sprites are over transparent objects, and texts in the world are over sprites.
3. Sprites that follow each other in this order with the same picture are one draw call, and so are those with up to eight pictures together (REQ-RND-067).
4. A world without a visible sprite has no pass, no shader, no pipeline, no buffer and no draw call for sprites.
5. Nothing is sent to the GPU while nothing changes. A sprite that moves or shows another part of its picture sends its row of 72 bytes, and makes no object on the GPU.
6. With temporal anti-aliasing, a sprite that moves leaves no trail and keeps its light.

## Verification

Tests of pictures are in `crates/vibe-engine/tests/render_features/sprites/`.

| Criterion | How |
|---|---|
| 1 | `req_rnd_045_the_nearer_sprite_is_in_front_and_then_the_later_entity`, and `req_rnd_045_sprites_are_sorted_from_far_to_near_and_then_by_entity` in `crates/vibe-engine/src/render/sprites/tests.rs` |
| 2 | `req_rnd_045_solid_objects_hide_sprites_and_sprites_hide_no_solid_object`, `req_rnd_045_a_sprite_writes_no_depth` and `req_rnd_045_sprites_are_over_transparent_objects_and_behind_texts` |
| 3 | `req_rnd_045_neighbours_are_one_draw_call_and_nothing_is_sent_twice`, and `req_rnd_067_neighbours_with_up_to_eight_pictures_are_one_draw_call` in `crates/vibe-engine/src/render/sprites/tests.rs` |
| 4 | `req_rnd_045_a_world_without_a_sprite_has_no_work_for_it`, and `vibe-benchmark counts --check tools/benchmark/counts.json` |
| 5 | `req_rnd_045_neighbours_are_one_draw_call_and_nothing_is_sent_twice`, and `later_frames_make_no_gpu_objects` in `crates/vibe-engine/tests/frame_counts.rs` |
| 6 | `req_rnd_045_a_sprite_that_moves_leaves_no_trail`, `req_rnd_045_a_sprite_leaves_no_more_trail_than_a_solid_surface_while_the_camera_turns` (in `motion.rs`), and `req_rnd_045_a_sprite_knows_its_place_of_the_frame_before_in_any_order` |

## Notes

Since issue #632 (ADR-0102), only the rows that changed are sent, and a row has 72 bytes: the place of its picture among the pictures of its draw call was added.

A trail is measured against frames drawn along the same path without the sprite (issue #880). While the camera turns, the light of a surface that depends on the view lags by a few frames in the history of temporal anti-aliasing; compared with the settled wall instead, the wall alone seemed to be a trail of 0.017 to 0.021 of the light of the sprite, and as much for a solid quad. Measured along the same path, a sprite leaves 0.00008 to 0.00012 behind, and a solid quad with the same picture 0.00012 to 0.00016.

The time to read and sort 10,000 sprites that all move is measured by `time_of_ten_thousand_moving_sprites` in `cost.rs`. It sets no limit; REQ-RND-067 does, with `time_of_many_bullets` in `many.rs`.
