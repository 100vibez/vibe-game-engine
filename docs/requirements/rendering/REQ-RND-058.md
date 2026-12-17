# REQ-RND-058: An orthographic camera draws the same picture from any distance behind what it shows

| Field | Value |
|---|---|
| ID | REQ-RND-058 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issues #791 and #706; issue #801; `docs/decisions/ADR-0135-orthographic-cameras-see-along-their-view.md` |
| Crates | `vibe-renderer` |

## Requirement

For an orthographic camera, the shadows of the sun and of lamps, the highlights and reflections of lit surfaces, the reflections on the screen and the sorting of lamps SHALL not depend on how far the camera stands behind what it shows, and the fog of the scene and of sprites SHALL not depend on where a place is across the view: the shadow maps of the sun SHALL cover what its view contains, and every place SHALL be seen along the direction of the view, from the plane of the camera.

## Rationale

The rays of an orthographic camera are parallel, so its distance does not change the picture. The renderer treated it as a camera at a point:

- The cascades of the sun's shadows are balls around the camera's position (`ShadowPass`). A camera further back than the shadow distance had no shadows at all. The editor's Top view of the demo's courtyard from 45 m, whose camera stands 65 m above the floor, showed no shadow of any wall, which made it pale (issue #791); a 2D game with its camera far back had the same (issue #706).
- Lit surfaces took the direction to the viewer from the camera's position (`surface.viewer`), so the highlights moved across the picture when the camera moved back, and the fog of the scene was measured from that position (issue #801).
- The reflections on the screen (`ssr_raymarch.wgsl`) sent each ray away from the direction to the camera's position, and moved its start off the surface by a part of the distance to the camera: 0.8 m for a camera 200 m back. Sprites and tile layers (`sprite.wgsl`) measured their fog from the camera's position, so a sprite at the side of the view was in more fog than one in the middle, at the same depth.
- The layers of the lamps' shadow maps went to the lamps nearest to the camera's position (`assign_local_shadows`): when they ran out, how far back the camera stood chose which lamps had shadows. The slices of the lamp clusters (`light_clusters.rs`) grow with the distance from the camera, so the lamps that a camera far back sees fell into one or two thick slices, and every pixel asked many lamps.

## Acceptance criteria

1. The cascades of the sun's shadows are centred as REQ-RND-006, criterion 5, says.
2. The picture of an orthographic camera 200 m from a floor with a pillar, a glossy ball and the sun that casts shadows differs from that of the same camera 10 m away in at most 0.5 % of its pixels by more than 2 of 255, and it has the shadows: it differs from the picture without the shadows of the sun in more than 1 % of its pixels.
3. Highlights and reflections of surfaces, text in the world included, take the direction to the viewer as the reverse of the view of an orthographic camera.
4. The fog of the scene and the air of the sky (REQ-RND-055) of a place seen by an orthographic camera are measured from the point of the camera's plane behind the place.
5. Pictures of perspective cameras do not change.
6. The reflections on the screen of an orthographic camera leave each surface along the reverse of the view, from a start as far off the surface as for a perspective camera of 60 degrees that sees the same height. The picture of a mirror floor with a glowing cube, seen with them by a camera 200 m back, differs from that of one 10 m back in at most 0.5 % of its pixels by more than 2 of 255, and from the picture without them in more than 0.5 % of its pixels.
7. The fog of sprites and tile layers seen by an orthographic camera is measured from the point of the camera's plane behind the place, as for surfaces (criterion 4). Two sprites at the same depth, one in the middle of the view and one 10 m to the side, with a camera 3 m in front of them, have the same colour within 2 of 255, and the fog shows.
8. When the layers of the lamps' shadow maps run out, they go first to the lamps nearest to the line of the view of an orthographic camera, and the same lamps get them from 10 m and from 500 m back.
9. The slices of the lamp clusters of an orthographic camera are counted from where the first lamp begins. 300 lamps seen from 60 m and from 1000 m back are sorted so that the pixels of the same 4000 places ask for the same number of lamps, within 1 %.

## Verification

| Criterion | Verification |
|---|---|
| 1 | The tests of REQ-RND-006, criterion 5: unit tests in `crates/vibe-renderer/src/csm/cascade.rs` and the picture test in `crates/vibe-engine/tests/render_features/shadows.rs` |
| 2, 3 | `req_rnd_058_an_orthographic_camera_far_back_draws_the_picture_of_one_near` in `crates/vibe-engine/tests/render_features/orthographic_view.rs` |
| 3, 4 | Inspection of `toward_viewer` and `eye_of` in `crates/vibe-renderer/src/shaders/surface/shared.wgsl`, which the deferred, forward and text surfaces use; the air by REQ-RND-055, criterion 5 |
| 5 | The pictures of the demo's courtyard in perspective in the editor, before and after, are the same in every pixel (pull request of issue #791); the tests of `render_features` with perspective cameras pass unchanged; for issue #801, `scripts/same_pictures.sh` and the renderer counts (`tools/benchmark/counts.json`) are the same before and after |
| 6 | `req_rnd_058_the_reflections_on_the_screen_do_not_depend_on_the_distance` in `orthographic_view.rs`; `toward_viewer` and `start_offset` in `crates/vibe-renderer/src/shaders/ssr_raymarch.wgsl` |
| 7 | `req_rnd_058_sprites_at_one_depth_have_the_same_fog` in `orthographic_view.rs`; `eye_of` in `crates/vibe-renderer/src/shaders/sprite.wgsl`, which tile layers also use |
| 8 | `req_rnd_058_an_orthographic_camera_gives_the_same_lights_layers_from_any_distance` in `crates/vibe-renderer/src/local_shadows.rs` |
| 9 | `req_rnd_058_an_orthographic_camera_far_back_sorts_lamps_as_one_near` in `crates/vibe-renderer/src/light_clusters.rs`; `every_place_finds_the_lamps_that_reach_it` there still finds every lamp with an orthographic camera |

## Notes

The fog of an orthographic view still depends on how far back the camera stands: a place is seen through the fog between it and the camera's plane (criterion 4), as in ADR-0135. What does not change is the fog across the view.

The view of the cascades (REQ-RND-007, criterion 5) and the probe grid of indirect light (REQ-RND-066) follow an orthographic camera too.

The editor's orthographic views (REQ-EDITOR-144) show their shadows from any distance with this requirement.
