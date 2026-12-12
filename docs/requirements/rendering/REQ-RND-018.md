# REQ-RND-018: Shadow maps are drawn again only when needed

| Field | Value |
|---|---|
| ID | REQ-RND-018 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Measurements in issue #100 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The renderer SHALL draw a shadow map of a directional light again only when its content can have changed, and the picture SHALL be the same as if it was drawn in every frame.

## Rationale

Before this was implemented, every cascade drew every object of the scene in every frame (`ShadowPass` in `crates/vibe-renderer/src/pass/shadow_pass.rs`). In the base scene of Intel Sponza that took 4.7 ms of a 21 ms frame at 1920×1080 on an Apple M5, although nothing in the scene moved.

## Acceptance criteria

1. When neither the camera, the light nor an object changes, a second frame draws no shadow map.
2. When an object moves, appears, disappears or changes its mesh, the maps that contain its old or new place are drawn again in the same frame. Others are not.
3. When the light changes its direction, all maps are drawn again in the same frame.
4. When only the camera moves, a map is drawn again when the area that it covers no longer contains what the camera needs.
5. Objects outside the area of a map are not drawn into it. Objects between the light and the area are.
6. The shadows have the same edges and the same quality as with maps that are drawn in every frame, also while the camera moves.
7. A change of the shadow settings or of the window has no effect on these rules.

## Verification

The tests whose names begin with `req_rnd_018_` are in `crates/vibe-engine/tests/render_features/shadow_maps.rs`. They read from the counters of REQ-RND-013 which maps a frame has drawn. The picture tests are in `shadows.rs` and `changes.rs` beside it.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_018_a_still_scene_draws_no_map_after_the_first_frame`. **Not met** in the frames after an object has stopped, see below |
| 2 | `req_rnd_018_an_object_that_moves_draws_only_the_maps_of_its_places`, `req_rnd_018_an_object_that_appears_or_vanishes_draws_only_the_maps_of_its_place` and `req_rnd_018_an_object_with_another_mesh_draws_only_the_maps_of_its_place`. The pictures: `shadows_follow_objects_that_move_and_vanish`, and `an_object_that_has_just_stopped_…`, `shadows_are_right_when_they_are_switched_on_again` and `the_shadow_follows_the_alpha_of_a_material` in `changes.rs` |
| 3 | `req_rnd_018_a_light_that_turns_draws_all_maps` |
| 4 | `shadows_are_right_after_the_camera_has_moved` |
| 5 | `req_rnd_018_a_map_draws_the_objects_of_its_area_and_those_towards_the_light`, and `req_rnd_018_an_object_high_above_the_ground_throws_its_shadow` for objects up to 90 m above the ground. **Not met** for objects that are further away, see below |
| 6 | `shadows_are_right_after_the_camera_has_moved`, and REQ-RND-006 |
| 7 | `req_rnd_018_new_settings_and_a_new_size_of_the_window_change_no_rule` goes through the criteria 1, 2 and 3 again after each change. The first frame after a change draws all maps once, because the pass is made anew |

Two criteria are not met in every case, so the status stays `Implemented`:

- **Criterion 1:** in the 30 frames after an object has stopped, its maps are drawn although nothing changes. In 29 of them it is still drawn as an object that moves, and the last one draws all still objects of its maps. After that, no map is drawn. The cause is in `pass/shadow_pass.rs`, which draws an object for being marked as moving, and not for having moved.
- **Criterion 5:** a map begins 100 m before its area (`CASTER_DISTANCE` in `csm/cascade.rs`). What is further towards the light is cut off: a cube 90 m above the ground throws its shadow, and one at 150 m throws none.

Measured in Sponza on an Apple M5: with a still camera, the pass is below 0.3 ms. It took 4.7 ms before.

## Notes

REQ-RND-006 (shadows stay still while the camera moves) has to stay true.

Objects that move all the time, such as characters, make their maps change in every frame. The still objects are then drawn once, and the moving ones on top of them. The same for point and spot lights is a later improvement (step 7 of the renderer design).
