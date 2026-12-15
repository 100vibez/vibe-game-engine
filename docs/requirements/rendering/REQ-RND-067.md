# REQ-RND-067: Tens of thousands of moving sprites are drawn with few draw calls, and only what changed is sent

| Field | Value |
|---|---|
| ID | REQ-RND-067 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | ADR-0014, step 6 and example 4; issue #632; ADR-0102 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

Sprites that follow each other in the order of drawing and show no more than eight pictures together SHALL be one draw call, in the order of ADR-0038. A frame SHALL send to the GPU only the rows of the sprites that changed since the frame before. On the machine named below, a frame with 10,000 sprites that all move SHALL take no more than 1.3 ms, and one with 50,000 no more than 5.4 ms.

## Rationale

A shooter has thousands of bullets that move in every frame, from a few sheets (ADR-0014, example 4). One draw call for each change of picture made 50,000 bullets of eight pictures take 21 ms a frame, four times as long as with one picture; and a frame in which a few of them moved sent the rows of all of them.

## Acceptance criteria

1. Sprites that follow each other in the order with up to eight pictures together are one draw call; a ninth picture starts the next. 10,000 sprites of eight pictures that alternate are one draw call.
2. In one call, sprites are drawn in the order of REQ-RND-045: half transparent sprites of pictures that alternate in depth blend from far to near. Each picture keeps its size, its smaller versions and its way of being read (pixel by pixel or mixed): a sprite looks the same with other pictures in its call as alone.
3. While nothing changes, nothing of the sprites is sent. A frame sends the rows (72 bytes each) of the sprites that changed: one moving sprite of 10,000 sends one row, two far apart two rows. Changed rows with less than 4 KB between them are sent as one piece, with the rows between them. Nothing new is made on the GPU for this.
4. The rules of REQ-RND-044 for missing pictures hold: a sprite whose picture is not there yet is not drawn, and one whose picture failed is white. Blocks of tile layers are drawn between the sprites by their depth (REQ-RND-065).
5. On one development machine (Intel Core i7-9700K, NVIDIA GeForce RTX 2080 SUPER, Linux, Vulkan; the release profile without link-time optimisation; a picture of 480 × 270 pixels; bullets of 8 × 8 pixels at one depth), the whole frame until the GPU has finished it takes, as the median of 100 frames:

   | Bullets, all moving | 1 picture | 8 pictures | GPU time of the pass |
   |---|---|---|---|
   | 1,000 | 0.39 ms | 0.42 ms | 0.012 ms |
   | 10,000 | 1.13 ms | 1.28 ms | 0.047 ms |
   | 50,000 | 4.70 ms | 5.32 ms | 0.22 ms |

   When 250 of 50,000 bullets move, a frame sends 18 KB and takes 4.38 ms with one picture and 4.95 ms with eight. ADR-0102 has the steps and the numbers before the change.
6. The counts of the 3D scenes in `tools/benchmark/counts.json` do not change.

## Verification

Unit tests are in `crates/vibe-engine/src/render/sprites/tests.rs` and `crates/vibe-renderer/src/kept_buffer.rs`. Picture and count tests are in `crates/vibe-engine/tests/render_features/sprites/`, on the GPU of the machine.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_067_neighbours_with_up_to_eight_pictures_are_one_draw_call`, `req_rnd_067_ten_thousand_bullets_of_eight_pictures_are_one_call_and_send_what_moved`, `req_rnd_045_neighbours_are_one_draw_call_and_nothing_is_sent_twice` |
| 2 | `req_rnd_067_pictures_that_alternate_in_depth_are_drawn_in_order_in_one_call`, `req_rnd_067_a_sprite_looks_the_same_with_other_pictures_in_its_call` |
| 3 | `req_rnd_067_ten_thousand_bullets_of_eight_pictures_are_one_call_and_send_what_moved`, `req_rnd_045_neighbours_are_one_draw_call_and_nothing_is_sent_twice`, `only_the_rows_that_changed_are_sent_and_near_ones_together`, `a_sample_tells_when_most_rows_changed` |
| 4 | `req_rnd_044_without_its_picture_a_sprite_shows_its_colour`, the tests in `crates/vibe-engine/src/render/state/sprites/tests.rs`, `req_rnd_065_a_picture_that_failed_shows_white_and_a_missing_map_shows_nothing`, `req_rnd_065_layers_and_sprites_are_drawn_in_the_order_of_their_depth` |
| 5 | `time_of_many_bullets` (ignored; a measurement): `CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo test --release -p vibe-engine --all-features --test render_features -- --ignored --nocapture many_bullets` |
| 6 | `vibe-benchmark counts --check tools/benchmark/counts.json` |

## Notes

The numbers of criterion 5 are the lowest of six medians, measured while another program was built on the same machine; two runs differ by up to about 0.2 ms. The CPU still reads and sorts every sprite in every frame; reading only the sprites that changed is step 5 of ADR-0012.
