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

Picture tests are in `crates/vibe-engine/tests/render_features/shadows.rs`.

| Criterion | Test |
|---|---|
| 2 | `shadows_follow_objects_that_move_and_vanish`, and `an_object_that_has_just_stopped_…`, `shadows_are_right_when_they_are_switched_on_again` and `the_shadow_follows_the_alpha_of_a_material` in `changes.rs`. That the other maps are not drawn is not tested |
| 4 | `shadows_are_right_after_the_camera_has_moved` |
| 6 | `shadows_are_right_after_the_camera_has_moved`, and REQ-RND-006 |
| 1, 3, 5, 7 | By inspection of `pass/shadow_pass.rs`. The counters of REQ-RND-013 exist, but no test uses them for these criteria yet |

Measured in Sponza on an Apple M5: with a still camera, the pass is below 0.3 ms. It took 4.7 ms before.

## Notes

REQ-RND-006 (shadows stay still while the camera moves) has to stay true.

Objects that move all the time, such as characters, make their maps change in every frame. Drawing the still objects once and the moving ones on top is a later improvement, as is the same for point and spot lights (step 7 of the renderer design).
