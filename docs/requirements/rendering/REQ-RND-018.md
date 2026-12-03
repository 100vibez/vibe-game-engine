# REQ-RND-018: Shadow maps are drawn again only when needed

| Field | Value |
|---|---|
| ID | REQ-RND-018 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Measurements in issue #100 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The renderer SHALL draw a shadow map of a directional light again only when its content can have changed, and the picture SHALL be the same as if it was drawn in every frame.

## Rationale

Every cascade draws every object of the scene in every frame (`ShadowPass` in `crates/vibe-renderer/src/pass/shadow_pass.rs`). In the base scene of Intel Sponza that takes 4.7 ms of a 21 ms frame at 1920×1080 on an Apple M5, although nothing in the scene moves.

## Acceptance criteria

1. When neither the camera, the light nor an object changes, a second frame draws no shadow map.
2. When an object moves, appears, disappears or changes its mesh, the maps that contain its old or new place are drawn again in the same frame. Others are not.
3. When the light changes its direction, all maps are drawn again in the same frame.
4. When only the camera moves, a map is drawn again when the area that it covers no longer contains what the camera needs.
5. Objects outside the area of a map are not drawn into it. Objects between the light and the area are.
6. The shadows have the same edges and the same quality as with maps that are drawn in every frame, also while the camera moves.
7. A change of the shadow settings or of the window has no effect on these rules.

## Verification

Rendering feature tests that compare pictures with and without kept maps, for criteria 2, 3, 4, 6 and 7. Criteria 1 and 5 with the counters of REQ-RND-013, or with a counter of the pass until they exist.

## Notes

REQ-RND-006 (shadows stay still while the camera moves) has to stay true.

Objects that move all the time, such as characters, make their maps change in every frame. Drawing the still objects once and the moving ones on top is a later improvement, as is the same for point and spot lights (step 7 of the renderer design).
