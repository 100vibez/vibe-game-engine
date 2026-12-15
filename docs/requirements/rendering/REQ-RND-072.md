# REQ-RND-072: The sun's shadows reach over what a camera far from the scene shows

| Field | Value |
|---|---|
| ID | REQ-RND-072 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #872, found in #843; `docs/decisions/ADR-0117-the-cascades-of-a-camera-far-from-the-scene.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The cascades of the sun SHALL reach over the scene that a camera far from every object shows, with as many texels for each pixel as a camera at the distance of the first cascade from the scene has, and SHALL be those of the settings for a camera near an object.

## Rationale

The cascades reach from their centre as far as the settings say: for the default shadow distance of a light, 50 m, they reach 3.72, 8.91, 20.7 and 50 m. Seen from 60 m above the floor of a new scene, nothing lies within 50 m of the camera; the shadows that showed were those of places inside the square of the last map, which reaches down along the light, and the shadow of a box on its border faded from dark to none across the box (issue #872). From a slant, 60 m up, almost nothing had a shadow. The first three maps covered only air.

The cascades that a view from above gets in their place are larger than any before, and in them a flat floor in the sun shadowed itself in faint rings: the compared depth was lowered by 0.75 texels of slope, while the comparison with a linear filter reads texels up to one texel away on each axis.

## Acceptance criteria

1. A camera with perspective whose distance to the box of the nearest object is no more than the first reach of the settings (for a single cascade, half of it), or that is inside the box of an object, has the reaches and the texel sizes of the settings.
2. A camera with perspective further away has every reach of the settings multiplied by the same factor, so that the first cascade reaches the box of the nearest object (a single cascade, twice as far). Straight down from 60 m above the floor of a new scene (a slab of 2000 × 0.1 × 2000 m with its top at 0) under the sun of a new scene, the shadow of each box of 3 m by 3 m, up to 45 m from the middle of the picture, takes more than 95 % of the sun's light away at a place in it, among them the box of 3 × 4 × 3 m at (10, 2, −10).
3. The factor does not make the cascades reach further than the camera's far plane, unless the settings already do.
4. An orthographic camera has cascades that reach at least from the middle of its picture to its corners.
5. Seen at a slant from 60 m up, the open floor in the sun 150 m to 350 m away is not darker with the shadows of the sun than without them: by less than 0.05 of 255 on average and by at most 2 of 255 at any pixel.
6. A kept map is drawn again when the move of the camera from its centre plus the change of its reach is more than a tenth of the reach, or when the reach that the settings give changes.

## Verification

| Criterion | Test |
|---|---|
| 1 | `a_camera_near_the_scene_keeps_the_reaches_of_the_settings` in `crates/vibe-renderer/src/csm/cascade.rs` |
| 2 | `the_first_cascade_of_a_high_camera_reaches_the_nearest_object`, `a_single_cascade_of_a_high_camera_reaches_beyond_the_nearest_object` in `cascade.rs`; the picture test `req_rnd_072_every_box_has_its_whole_shadow_seen_from_60_m` in `crates/vibe-engine/tests/render_features/sun_shadow_reach.rs`, on the GPU |
| 3 | `cascades_reach_no_further_than_the_far_plane` in `cascade.rs` |
| 4 | `the_cascades_of_an_orthographic_camera_reach_the_corners_of_its_picture` in `cascade.rs` |
| 5 | The picture test `req_rnd_072_the_open_floor_does_not_shadow_itself_far_away` in `sun_shadow_reach.rs`, on the GPU |
| 6 | Inspection: `ShadowPass::update` in `crates/vibe-renderer/src/pass/shadow_pass.rs` |

Before the change, on an Apple M5, the shadow of the box at (10, 2, −10) takes 0.089 of the sun's light at the place measured, and with the slope bias of 0.75 texels the open floor is darker by 0.99 of 255 on average and by 12 at most.

## Notes

The cascades of a camera stay independent of the direction it looks in, so turning draws no map again (REQ-RND-018). A camera inside the box of a large object, such as a terrain of one mesh, keeps the cascades of the settings.
