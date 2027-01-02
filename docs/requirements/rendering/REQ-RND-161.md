# REQ-RND-161: Ground is drawn from a grid of heights

| Field | Value |
|---|---|
| ID | REQ-RND-161 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1620 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

An entity with the component `Terrain` names a folder in the form of [REQ-ASSET-045](../assets/REQ-ASSET-045.md). The ground of that folder SHALL be drawn from its heights: near the eye at the finest posts that the folder has there, further away at wider ones, without a gap and without a step where the spacing changes, where two tiles meet and where the posts of one level end inside a wider one. It SHALL be lit and shadowed as any surface of its colour, throw its shadow in the light of the sun, hide what is behind it, and leave out the paved part of a road that the folder marks.

## Rationale

The engine drew ground only as a model. A model of a valley is either too coarse near the road or too heavy far from it, it is one piece for the view and for the shadow maps, and it cannot be the far mountains and the verge of a road at once. A grid of heights is drawn at the spacing that the distance asks for, from the same numbers that the collider is made of ([REQ-PHYS-046](../physics/REQ-PHYS-046.md)). How it is drawn, and what else was weighed: [ADR-0230](../../decisions/ADR-0230-ground-from-a-grid-of-heights.md).

## Acceptance criteria

1. The ground is drawn as square pieces of one count of cells, in rings around the eye; the posts of a ring are twice as far apart as those of the ring inside it. Whatever the place of the eye, over the ground or beside it, every place on the plan that has heights is in exactly one piece, and no piece lies where there are none.
2. Two pieces that meet have one border: the corners of both along it are at the same places and heights, whatever their spacings, and also where the finer piece reads the heights of a finer level than the other. That holds for heights that do not lie on a line between the posts of the wider level, so a folder need not keep such a rule at the end of a level.
3. Near the eye the finest posts are drawn, and no corner of a piece moves by a step when the eye moves: towards the far side of its ring every second post slides onto the post before it, and has arrived before the next ring begins.
4. In the picture there is no gap: from eyes over the finest posts, over the end of the finest level on each side seen from both sides, over a corner of four wide tiles, over wide posts only and from high up, no pixel shows what lies under the ground, with heights that have no order from post to post.
5. The ground is drawn at the heights of its posts: a mark whose top is 40 mm over the ground at a fine post near the eye is seen and one that is 40 mm under it is not; at wider posts further away the same holds for 150 mm.
6. Level ground of one colour gives the picture that a plane of that colour gives at its height, with a body on it, in light and in the shadow of the body: the two pictures differ by less than 0.004 of the range, and the shadow of the body is on the ground.
7. The ground throws its shadow on itself in the light of the sun: behind a ridge, under a low sun, the ground has less than 0.8 of the light that it has in the open, and without shadows both places have the same light within a tenth. Where the picture has wider posts than the map of the sun, the brow of a wall of 75 degrees that faces the sun does not shade the wall: at most one place in 200 on it has less than 0.9 of the light that it has without shadows, and a body in front of the wall still shades it.
8. Far ground hides what is behind it: a mark behind a ridge is not seen from an eye that is low, and is seen from one that is high.
9. Where the folder has a map of a road, no ground is drawn further than 100 mm inside the paved part, near the eye and from far, and ground is drawn up to its edge. The same holds for the depth that tools read ([REQ-RND-037](REQ-RND-037.md)).
10. Every shader of the ground is valid WGSL in each form in which it is built.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_161_the_pieces_cover_the_ground_once_whatever_the_eye` in `crates/vibe-renderer/src/terrain/tests.rs` |
| 2 | `req_rnd_161_two_pieces_that_meet_have_one_border_whatever_their_spacings`, the same file; where two levels end at one line `req_rnd_161_pieces_have_one_border_where_two_levels_end_at_one_line` and `req_rnd_161_a_level_that_ends_with_the_next_has_the_posts_of_the_level_beyond` in `crates/vibe-renderer/src/terrain/tests/ends.rs`; that the shader places every corner where that arithmetic does, `req_rnd_161_the_shader_places_every_corner_where_the_arithmetic_of_the_pieces_does` in `crates/vibe-renderer/src/terrain/tests/on_gpu.rs` |
| 3 | `req_rnd_161_near_the_eye_the_finest_posts_are_drawn_and_far_from_it_wider_ones` and `req_rnd_161_no_corner_moves_by_a_step_when_the_eye_moves`, the same file |
| 4 | `req_rnd_161_the_ground_has_no_gap_where_its_pieces_tiles_and_spacings_meet` in `crates/vibe-engine/tests/render_features/terrain.rs`; `req_rnd_161_the_ground_has_no_gap_where_two_levels_end_at_one_line` (`terrain/ends.rs`): the finest level and the next end at one line, at 16, 32 and 64 cells |
| 5 | `req_rnd_161_the_ground_is_drawn_at_the_heights_of_its_posts`, the same file; `req_rnd_161_a_surface_10_mm_over_the_ground_hides_it_from_a_seat_out_to_260_m` (`terrain/precision.rs`): from a seat, and from 30 m and 60 m above |
| 6 | `req_rnd_161_the_ground_is_lit_and_shadowed_as_a_surface_of_its_colour`, the same file; `req_rnd_161_heights_in_whole_steps_leave_no_bands_under_a_sun_of_13_degrees` (`terrain/precision.rs`): smooth ground with heights in steps under a low sun is within 1.6 % of the same ground without steps in 999 of 1,000 pixels |
| 7 | `req_rnd_161_the_ground_throws_its_shadow_on_itself`, the same file; `req_rnd_161_the_sun_does_not_shine_through_where_two_levels_end_at_one_line` (`terrain/ends.rs`); `req_rnd_162_a_change_of_the_level_draws_the_maps_of_the_sun_again` (`terrain/kept_sun.rs`): after a change of the level ([REQ-RND-162](REQ-RND-162.md)) the shadow is that of a new renderer at that level; `req_rnd_162_a_map_of_the_sun_follows_how_far_the_finest_posts_of_the_picture_reach`, the same file: between High and Ultra, which have the same pieces in the map, too; `req_rnd_161_a_finer_tile_far_away_does_not_sink_the_ground_in_a_map_of_the_sun` (`terrain/same_spacing.rs`): a slab 0.9 m under ground with posts 1 m apart is in its shade, with a finer tile 73 m away as without one; `req_rnd_161_a_finer_tile_in_another_quarter_of_a_piece_does_not_sink_the_ground`, the same file: also in a map that reaches 144 m or 192 m, whose piece over the slab has the finer tile in another quarter; `req_rnd_161_the_picture_has_no_finer_ring_in_a_piece_than_the_terrain_says` (`crates/vibe-renderer/src/terrain/tests/finest.rs`); `req_rnd_161_a_piece_of_the_sun_has_finer_posts_over_all_of_it_or_none` and `req_rnd_161_the_quarters_of_a_piece_draw_the_ground_of_the_piece`, the same file; `req_rnd_161_a_fine_brow_does_not_shade_the_coarse_wall_behind_it` (`terrain/two_spacings.rs`) |
| 8 | `req_rnd_161_far_ground_hides_what_is_behind_it_from_a_low_eye_only`, the same file; a crest of one fine post that no wider post has: `req_rnd_161_a_crest_of_the_finest_posts_hides_what_is_behind_it` (`terrain/crest.rs`) and `req_rnd_161_the_piece_of_a_crest_that_no_wider_post_has_is_drawn` in `crates/vibe-renderer/src/terrain/tests/crest.rs` |
| 9 | `req_rnd_161_no_ground_is_drawn_on_the_paved_part_of_a_road`, the same file; the depth that tools read: `req_rnd_161_the_depth_that_tools_read_has_the_ground_but_not_on_a_road` (`terrain/tool_depth.rs`), near the eye only |
| 10 | `req_rnd_161_every_shader_of_the_ground_is_valid` in `crates/vibe-renderer/src/terrain/draw.rs` |

## Notes

The arithmetic of a corner is written twice, in `terrain::corner` and in the shader; criteria 1 to 3 test the first and criteria 4 and 5 the second. One test of criterion 2 reads every corner back from the shader and compares the two.

Not met, and stated:

- One terrain is drawn in a scene: the first that is found.
- The place, the turn and the scale of the entity are not read. The folder says where the ground lies.
- The folder is read whole when the entity appears, in the frame in which it appears.
- The ground is drawn where surfaces are lit after they are drawn, which is how every level of quality draws. With `Surface::Forward` it is not drawn.
- The ground is not in the shadow maps of lamps, in what reflection probes capture, in the mirrored view of water and in what bounced light is traced against.
- The road is not cut out of the shadow maps of the sun: the ground under a road shades what the road would shade.
- The colour is the far colour of the folder alone. The materials of the ground near the eye are a later part of issue #1620.
