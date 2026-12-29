# REQ-RND-158: A mesh can stand at many places without an entity for each

| Field | Value |
|---|---|
| ID | REQ-RND-158 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1622, from the audit for an open world (#1594) and the measured cost of the ground plants of a road |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-editor` |

## Requirement

One entity SHALL be able to carry a list of places at which its mesh is drawn. A frame SHALL decide for such an entity tile by tile and not place by place: on the CPU it does the work of one object for each tile, and writes one number of four bytes for each place that a view draws. Nothing else that a frame does SHALL grow with the number of the places, apart from what the GPU draws. How many of the places are drawn SHALL fall with the distance and with the level of hardware, and the same places SHALL be drawn every time.

## Rationale

Grass, scrub and stones are thousands of equal things. Equal things were drawn with one call before this, but each was an entity: read from the world, compared and walked for every view in every frame, whether it was drawn or not. On a road with 5,469 ground plants, 3,458 that drew nothing cost 0.9 ms of a frame of 9.8 ms (issue #1622, an Apple M5).

## Acceptance criteria

1. An entity with `Places`, a `Mesh` and a `Transform` draws its mesh once at each place of the list and not where the entity is. A place is a position, a turn and one scale, seen from the entity. The picture is, bit for bit, that of entities with the same mesh at the same places, for solid surfaces and for surfaces with holes. A mesh that is blended with what is behind it is not drawn at places.
2. There is no entity and no object of the table for a place. A view draws all places that have the same part of the mesh with one call, whatever the number of places and of tiles. A part is a piece of the model with one material. The levels of detail of a model are different parts, so tiles at different levels are different calls.
3. `near` and `far` of the component: up to `near` metres from a view every place is drawn, from `far` on none, and between them the part falls evenly. The distance is that of the tile, a cube of a fixed side into which the places are sorted. A tile draws the first of its places by rank. The rank follows from the place alone: the order in which the list was given does not change it, and a place that is added leaves the order of the others. A view without perspective draws every place that there is: on its picture nothing is smaller far away.
4. With levels of detail ([REQ-RND-155](REQ-RND-155.md)) a tile has one level, that of the size that one of its things has where the tile is nearest to the view. The finer level comes back at 15 % more than the size at which it went. A tile changes its level from one frame to the next. A tile that stands where it stood keeps its level when the table of objects is made again for another reason.
5. The places move with their entity, and go with it. While it moves they have the motion on the screen that an entity with the mesh has, for what is smoothed over time, and their shadows are drawn with those of moving things. Places that are another list begin without motion.
6. The choice `places` of the frame has the levels of hardware. It says which part of the places of each tile there is at all (rounded up, so a tile with one place has it at every level but `Off`), by what the distances of criterion 3 are multiplied, and whether the places are in the shadow maps of the sun. The lowest keeps a quarter to half of the distance, without those shadows. `Off` draws none.
7. A shadow map of the sun has the places that a camera in the middle of the map would draw. The choice follows from the map alone: a map that is kept is not drawn again because the camera has moved inside it. A map is made around the camera and kept while the camera is within a tenth of the reach of the map from there. So where few or none are drawn, a place that the camera draws can be without its shadow, and one that it does not draw can have one, while the camera is that near to where the map was made. A tile is on a map if the largest of its things is as large as a texel of the map, and then all of its things are. A lamp and a reflection probe choose from their own place.
8. The places are not in the scene of the rays and give no bounced light. They have no colliders.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_158_places_show_what_entities_at_the_same_places_show` in `crates/vibe-engine/tests/places.rs`; `req_rnd_158_places_show_the_holes_that_entities_show` and `req_rnd_158_a_mesh_that_is_blended_is_not_drawn_at_places` in `crates/vibe-engine/tests/places_holes.rs` |
| 2 | `req_rnd_158_ten_times_the_places_are_as_many_draw_calls_and_entities` and `req_rnd_158_tiles_of_one_mesh_are_one_draw_call` in the same file, `req_rnd_158_levels_with_one_material_share_their_rows` in `places_tests.rs`. The time of a frame with 0 to 30,000 places that draw nothing is measured with `vibe-benchmark places` and reported in the pull request |
| 3 | `req_rnd_158_a_tile_far_away_draws_fewer_of_its_places` and `req_rnd_158_a_view_without_perspective_draws_every_place_that_there_is` there, `req_rnd_158_fewer_places_are_drawn_from_near_to_far` in `crates/vibe-renderer/src/objects/placed/tests.rs`, and the tests of `crates/vibe-renderer/src/places.rs`: `req_rnd_158_every_place_is_in_one_tile_of_its_cube`, `req_rnd_158_the_order_does_not_depend_on_the_order_given`, `req_rnd_158_a_place_more_leaves_the_order_of_the_others`, `req_rnd_158_the_first_of_a_tile_are_spread_over_it`, `req_rnd_158_a_part_of_a_tile_is_rounded_up` |
| 4 | `req_rnd_158_a_tile_has_the_level_of_detail_of_its_nearest_place` and `req_rnd_158_a_tile_keeps_its_level_when_the_table_is_made_again` in `places.rs` of the engine tests, `req_rnd_158_the_size_of_one_is_that_of_its_ball_at_the_distance` and `req_rnd_158_a_lamp_and_a_probe_choose_from_their_place` in `placed/tests.rs` |
| 5 | `req_rnd_158_the_places_move_with_their_entity` in `places.rs` of the engine tests; `req_rnd_158_places_of_an_entity_that_moves_move_on_the_screen_as_an_entity_does` and `req_rnd_158_places_that_are_others_begin_without_motion` in `crates/vibe-engine/tests/places_moving.rs` |
| 6 | `req_rnd_158_a_lower_level_of_hardware_has_fewer_places_nearer_and_no_shadows` there, `req_rnd_158_a_level_of_hardware_moves_the_distances` in `placed/tests.rs`, `req_rnd_158_the_table_has_the_part_of_the_places_that_the_level_keeps` in `crates/vibe-engine/src/render/state/scene_objects/places_tests.rs` |
| 7 | `req_rnd_158_a_map_of_the_sun_has_what_a_camera_in_its_middle_draws` and `req_rnd_158_a_lamp_and_a_probe_choose_from_their_place` in `placed/tests.rs`; `req_rnd_158_a_map_of_the_sun_that_is_kept_has_the_places_of_where_it_was_made` in `places_holes.rs`; the tests of `crates/vibe-engine/tests/places_kept.rs` for maps and probes that are kept while the places change |
| 8 | `req_rnd_158_places_are_not_in_the_scene_of_the_rays` in `places_tests.rs`. That there are no colliders was checked by inspection: nothing in the physics reads the component |

## Notes

Not covered here, and planned under issue #1622: the last places of a tile shrinking before they go, wind, and the form of the list in a scene file and a pack. Until then a list is made in code. Not planned there: placing by rules or with a brush, and a choice of single places on the GPU.

Places that lie far from each other can have a tile each, and then a frame does for them what it does for as many objects: the saving is that of places that share tiles. The benchmark measures places that draw nothing; it does not bound what the list of a view costs for those that are drawn.

Each place has a row of the table, 272 bytes for each material of the mesh, on the GPU and in memory. The decision record says why ([ADR-0228](../../decisions/ADR-0228-places-are-rows-of-the-table-drawn-tile-by-tile.md)).
