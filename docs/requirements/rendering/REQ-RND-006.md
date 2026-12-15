# REQ-RND-006: Directional shadows stay still while the camera moves

| Field | Value |
|---|---|
| ID | REQ-RND-006 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Finding #41, `devlog/research/engine-review-2026-12-02.md`; issue #706 (criterion 5) |
| Crates | `vibe-renderer` |

## Requirement

The edge of a directional shadow on static geometry SHALL stay in the same place in the world while the camera moves or turns within a cascade.

## Rationale

Before this was implemented, the shadow map of each cascade was fitted to the view in a light space that was centred again in every frame. The step that should align it to whole texels had no effect, and shadow edges crawled when the camera moved.

The cascades were balls around the position of the camera (`ShadowPass::run`, `reaches()` in `crates/vibe-renderer/src/csm/cascade.rs`), for an orthographic camera too (issue #706). An orthographic camera shows the same picture from anywhere along its view axis, so it can stand far behind what it shows; then what it shows was outside of the fine cascades, or of all of them, and its shadows were coarse or missing. The editor's orthographic views stood only 20 units behind their focus point for this reason (REQ-EDITOR-144).

Two places on the view axis were considered for the centre of the cascades of an orthographic camera. The near plane needs nothing but the camera, but a camera with a near plane far in front of what it shows has the same problem as before. The place where the view meets the scene needs the objects, and puts the finest cascade where the picture shows something, as the position of a perspective camera does. Criterion 5 takes the second: the depth of the nearest middle of an object that the view shows. The middle and not the front of the object's bounds, because the ball around a large floor begins far in front of what the picture shows of it.

## Acceptance criteria

1. For every cascade, a fixed world point keeps its position within a shadow map texel, to within 0.05 texels, while the camera moves and turns in small steps.
2. The size of a cascade's shadow map in the world does not change while the camera moves or turns.
3. The TAA jitter does not change the cascades.
4. The existing directional shadow tests still pass.
5. An orthographic camera that moves along its view axis keeps the shadows of what it shows. Its cascades are centred on its view axis at the depth of the nearest middle of an object that the view shows, no nearer than the near plane and no further than the far plane; without such an object, at the near plane. A picture of an orthographic camera 200 units back from what it shows has the shadows of one 20 units back. The cascades of a camera with perspective are centred on its position.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `shadow_texels_stay_fixed_in_the_world` in `crates/vibe-renderer/src/csm/cascade.rs` |
| 3 | Inspection: `ShadowPass::run` (`crates/vibe-renderer/src/pass/shadow_pass.rs`) places each cascade from `cascade_center` and the reach of the cascade, and gives `cascade_center` the projection without the jitter |
| 4 | The `shadows` tests in `crates/vibe-engine/tests/render_features/shadows.rs` |
| 5 | `orthographic_cascades_are_centred_where_the_view_meets_the_scene`, `orthographic_cascades_without_a_shown_object_are_centred_at_the_near_plane` and `perspective_cascades_are_centred_on_the_camera` in `cascade.rs`; the picture test `req_rnd_006_an_orthographic_camera_far_back_has_the_shadows_of_one_near` in `shadows.rs` |

## Notes

Fitting a sphere instead of a box covers more area with the same number of texels, so shadows become slightly less sharp.

How far the cascades reach from their centre, for a camera far from every object and for an orthographic camera whose picture is wider than the shadow distance, is [REQ-RND-072](REQ-RND-072.md).

The centre of the cascades of an orthographic camera follows the objects. When the nearest object that the view shows moves along the view axis, or another one becomes the nearest, the centre moves with it, and a cascade is drawn again once the centre has moved by a tenth of its reach ([REQ-RND-018](REQ-RND-018.md)), as when a perspective camera moves.
