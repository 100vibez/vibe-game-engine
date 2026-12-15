# REQ-RND-058: An orthographic camera draws the same picture from any distance behind what it shows

| Field | Value |
|---|---|
| ID | REQ-RND-058 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issues #791 and #706; issue #801, first point; `docs/decisions/ADR-0077-orthographic-cameras-see-along-their-view.md` |
| Crates | `vibe-renderer` |

## Requirement

For an orthographic camera, the shadows of the sun, the highlights and reflections of lit surfaces and the fog of the scene SHALL not depend on how far the camera stands behind what it shows: the shadow maps of the sun SHALL cover what its view contains, and every place SHALL be seen along the direction of the view, from the plane of the camera.

## Rationale

The rays of an orthographic camera are parallel, so its distance does not change the picture. The renderer treated it as a camera at a point:

- The cascades of the sun's shadows are balls around the camera's position (`ShadowPass`). A camera further back than the shadow distance had no shadows at all. The editor's Top view of the demo's courtyard from 45 m, whose camera stands 65 m above the floor, showed no shadow of any wall, which made it pale (issue #791); a 2D game with its camera far back had the same (issue #706).
- Lit surfaces took the direction to the viewer from the camera's position (`surface.viewer`), so the highlights moved across the picture when the camera moved back, and the fog of the scene was measured from that position (issue #801).

## Acceptance criteria

1. With a perspective camera the cascades are centred on its position. With an orthographic camera they are centred on its axis, in the middle of the depths that the bounds of the objects in its view span, or at its near plane when its view contains none.
2. The picture of an orthographic camera 200 m from a floor with a pillar, a glossy ball and the sun that casts shadows differs from that of the same camera 10 m away in at most 0.5 % of its pixels by more than 2 of 255, and it has the shadows: it differs from the picture without the shadows of the sun in more than 1 % of its pixels.
3. Highlights and reflections of surfaces, text in the world included, take the direction to the viewer as the reverse of the view of an orthographic camera.
4. The fog of the scene and the air of the sky (REQ-RND-055) of a place seen by an orthographic camera are measured from the point of the camera's plane behind the place.
5. Pictures of perspective cameras do not change.

## Verification

| Criterion | Verification |
|---|---|
| 1 | Unit tests `req_rnd_058_*` in `crates/vibe-renderer/src/csm/center.rs` |
| 2, 3 | `req_rnd_058_an_orthographic_camera_far_back_draws_the_picture_of_one_near` in `crates/vibe-engine/tests/render_features/orthographic_view.rs` |
| 3, 4 | Inspection of `toward_viewer` and `eye_of` in `crates/vibe-renderer/src/shaders/surface/shared.wgsl`, which the deferred, forward and text surfaces use; the air by REQ-RND-055, criterion 5 |
| 5 | The pictures of the demo's courtyard in perspective in the editor, before and after, are the same in every pixel (pull request of issue #791); the tests of `render_features` with perspective cameras pass unchanged |

## Notes

Not covered here, and left to issue #801: the reflections of the screen-space pass, which take the camera's position of their own, and the fog of sprites.

The editor's orthographic views (REQ-EDITOR-144) show their shadows from any distance with this requirement.
