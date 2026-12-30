# REQ-RND-155: A model can have levels of detail

| Field | Value |
|---|---|
| ID | REQ-RND-155 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1670, from the measured cost of a scanned wood |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-assets`, `vibe-editor` |

## Requirement

A model SHALL be able to carry several levels of the same object, from fine to coarse. In each frame every instance SHALL be drawn in the level that fits its size on the screen. How soon the levels change SHALL be one choice of the frame, and one of its values SHALL draw the finest level always.

## Rationale

Most triangles of a landscape belong to things that cover a few pixels. They cost time in the picture and again in each shadow map, and nobody sees them. A level that is chosen once when a place is loaded is wrong as soon as the camera moves.

## Acceptance criteria

1. A node of a model file whose name ends in `_LOD` and a number, in capitals or not, belongs to that level with everything that hangs on it, whatever the names of that. Levels go from 0 to 15. A number that a modelling program puts after a point to keep names apart belongs to the name before. A node without such an end belongs to every level. A thing without a node for a coarser level keeps the one before, and an empty node draws nothing.
2. The import setting `lod_sizes` says at which size on the screen each level gives way to the next, and with one number more, below which nothing is drawn. Sizes that are missing are half of the one before, the first 0.5. Sizes that are not above 0 or do not get smaller are reported and not used. A pack has the setting.
3. The size is the diameter of the ball around the finest level as a part of the height of the picture, so the scale of an instance and the zoom of a camera count. It is taken as in the middle of the picture: a camera that turns changes no level. All parts of an instance have the same level.
4. The finer level comes back at 15 % more than the size at which it went.
5. If the choice of the frame has a change-over, a step of one level in view takes that time. No pixel is empty meanwhile: two levels of the same solid shape and material give the same picture during the change as after it, with deferred and with forward lighting. The part of the new level grows evenly, also in the glow that comes from beside the picture. Out of view, and over more than one level, it changes at once. The picture has not settled ([REQ-RND-053](REQ-RND-053.md)) before the change has ended.
6. The shadow maps of the sun, the shadow maps of lamps and the reflection probes choose levels of their own. The choice for a map of the sun depends on the map and the thing alone: a camera that sees another level has no map drawn again. A level whose nodes have no mesh takes no shadow of the sun away: the map has the finer level before it that has a mesh, or the first that has one. A probe that is captured during a change has no trace of it. The mirror of level water follows the camera and is one or two levels coarser (REQ-RND-093, criterion 7): never at a level without a mesh while the camera still sees the thing, without what the camera leaves out for its size, and with one level of a thing also during a change.
7. With the choice at its lowest value the finest level that has a mesh is drawn, for the camera, in shadow maps, in water and in the glow beside the picture. The picture is that of a file that has this level alone, except for parts that are seen through: those that belong to different numbers of levels are sorted apart, also where the file with one level would sort them as one. The other values multiply the sizes. A scene without levels has the same picture, bit for bit, at every value.
8. Solid instances in the same level are drawn with one call, as far as they share a mesh and a material. What is seen through is drawn one by one, from the back to the front. The counts of a frame have the draw calls and triangles of what the frame draws for the camera and of each shadow map of the sun, each object once.
9. Rays, bounced light, colliders and the boxes of models have the finest level that has a mesh. A collider for a mesh that is named has that mesh, whatever its level.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_155_the_name_of_a_node_says_its_level` and `req_rnd_155_nodes_are_shared_out_among_the_levels` in `crates/vibe-assets/src/model/levels.rs`, with `req_rnd_155_a_part_of_a_level_ends_no_other_thing` |
| 2 | `req_rnd_155_sizes_that_are_not_given_are_halves` in the same file, `req_rnd_155_only_sizes_that_get_smaller_are_taken_from_the_settings` in `crates/vibe-engine/src/asset_loader/settings.rs`, `req_rnd_155_a_pack_has_the_sizes_of_the_levels_of_a_model` in `crates/vibe-assets/tests/import_settings.rs`. The line in the log was checked by inspection |
| 3 | `req_rnd_155_a_level_follows_from_the_size` in `crates/vibe-renderer/src/objects/levels/tests.rs`, `req_rnd_155_the_size_on_the_screen_chooses_the_level` in `crates/vibe-engine/tests/mesh_levels.rs` |
| 4 | `req_rnd_155_a_thing_at_the_border_does_not_flicker` in `levels/tests.rs`, and the second test of criterion 3 |
| 5 | `req_rnd_155_only_a_step_in_view_has_a_change_over` in `levels/tests.rs`, `req_rnd_155_a_row_keeps_a_change_beside_the_coat` in `crates/vibe-renderer/src/pbr/level_change.rs`, `req_rnd_155_one_level_gives_way_to_the_next_without_a_hole` in `mesh_levels.rs`, `req_rnd_155_what_moves_while_it_changes_has_its_own_motion` in the same file, `req_rnd_155_a_change_of_level_is_waited_for` in `crates/vibe-engine/tests/render_features/settling.rs`, `req_rnd_155_the_glow_from_beside_the_picture_goes_with_the_level`, `req_rnd_155_a_change_outlives_a_new_table_and_not_a_new_model` and `req_rnd_155_water_mirrors_the_new_level_while_the_old_one_goes` in `crates/vibe-engine/tests/mesh_levels/changing.rs` |
| 6 | `req_rnd_155_a_shadow_map_chooses_for_itself_and_is_kept` and `req_rnd_155_a_reflection_probe_keeps_no_trace_of_a_change` in `mesh_levels.rs`, `req_rnd_155_the_map_of_a_lamp_that_is_kept_follows_the_choice` in `mesh_levels/changing.rs`, `req_rnd_155_a_shadow_map_leaves_out_what_is_smaller_than_a_texel` and `req_rnd_155_the_eye_of_a_lamp_follows_from_its_matrix` in `levels/tests.rs`; for the mirror, `req_rnd_155_no_level_without_a_mesh_takes_a_thing_out_of_the_mirror` in `mesh_levels/mirrored.rs`, `req_rnd_155_an_empty_last_level_takes_no_shadow_of_the_sun_away` and `req_rnd_155_an_empty_first_level_takes_no_shadow_of_the_sun_away` in `mesh_levels/empty.rs`, `req_rnd_155_a_coarser_view_stops_at_the_last_level_with_objects`, `req_rnd_155_a_thing_too_small_for_the_camera_is_in_no_coarser_view` and `req_rnd_155_a_coarser_view_has_one_level_while_two_change_over` in `levels/tests.rs`, `req_rnd_155_a_change_over_has_one_level_in_the_mirror` in `mesh_levels/mirrored.rs` |
| 7 | `req_rnd_155_off_draws_the_finest_as_a_model_without_levels` in `mesh_levels.rs`, `req_rnd_155_off_draws_the_first_level_that_has_a_mesh` and `req_rnd_155_what_is_seen_through_is_sorted_with_the_parts_of_its_levels` in `mesh_levels/finest.rs`; `scripts/same_pictures.sh` against `develop`, reported in the pull request |
| 8 | `req_rnd_155_things_in_the_same_level_are_drawn_together`, `req_rnd_155_the_counts_have_what_the_frame_draws` and the tests of criteria 3 and 6 in `mesh_levels.rs` |
| 9 | `req_rnd_155_the_table_has_every_level_and_light_sees_the_finest` in `crates/vibe-engine/src/render/state/scene_objects/level_tests.rs` and `req_rnd_155_light_sees_the_finest_level_that_has_a_mesh` there, `req_rnd_155_a_collider_has_the_finest_level_or_the_mesh_that_is_named` in `crates/vibe-engine/src/model_colliders/geometry.rs`, `req_rnd_155_a_coarse_level_elsewhere_moves_no_shadow` in `mesh_levels.rs` |

## Notes

Not covered: making coarse levels from a fine one, stand-ins for whole places (#1621), scattered plants (#1622), loading levels one by one, and leaving out what other things hide. The editor picks a thing by its finest level, also where a coarser one or nothing is drawn.
