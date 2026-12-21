# REQ-EDITOR-170: The camera of the viewport starts with the horizon in the upper part of the picture

| Field | Value |
|---|---|
| ID | REQ-EDITOR-170 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #698 |
| Crates | `vibe-editor` |

## Requirement

The camera of the viewport SHALL start with a view of the origin from a little above the ground in which the horizon lies in the upper part of the picture; a new scene SHALL start with that view, and a scene first opened in 3D without a kept view SHALL start at its active camera when usable.

## Rationale

A new scene has a sun and a sky (REQ-EDITOR-097). The editor's camera started 30 degrees above the origin with a vertical field of view of 45 degrees, so the horizon was 7.5 degrees above the top edge of the picture: the viewport showed the ground grid and nothing of the sky the user was given. The view a shipped engine gives a new level is that of a person a little above the ground, looking slightly down: the horizon in the upper part of the picture with the sky above it, and the ground below it receding to the horizon.

The horizon lies a quarter of the height of the picture below its top edge. The camera then looks 11.7 degrees down; 10 metres from the origin its eye is 2 metres above the ground, as high as the camera of a new scene (`crates/vibe-editor/src/scene/starter.rs`). The direction from which it looks, from between +X and +Z, stays what it was, so that the sun of a new scene still comes from the right of the view (REQ-EDITOR-097).

A new scene had the camera of the scene before it, wherever the user had left it. A new scene now starts with the start view, as Home puts it back (REQ-EDITOR-043).

A scene made by someone is not empty, and the start view is not made for it: from 10 metres at the height of a person, the camera of the editor stood behind the back wall of the demo's courtyard and showed nothing but that wall. The active camera gives the first view in 3D. Later visits restore the user's view (REQ-EDITOR-282).

## Acceptance criteria

1. The view the camera starts with, in perspective: the horizon is 0.24 to 0.26 of the height of the picture below its top edge; the origin is in the middle of the picture; the bottom edge of the picture shows the ground; the eye is 1.5 to 2.5 metres above the ground.
2. File > New Scene and File > New Empty Scene put the camera back to the view it starts with, whatever the camera was before; the speed of the camera stays what the user chose (REQ-EDITOR-142).
3. On a first visit in 3D without a kept view, the editor looks in perspective from the scene's usable active camera along its direction, or starts at the start view without one. Opening an already open scene and switching tabs restore the chosen scene's own view (REQ-EDITOR-282, criteria 2 and 4).
4. In the viewport's picture of a new scene, with the grid drawn, the sky is above the horizon: the top fifth of the picture is the blue of the sky, and the part below the horizon is not.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_170_the_start_view_has_the_horizon_in_the_upper_part` in `crates/vibe-editor/src/viewport.rs` |
| 2 | `req_editor_170_a_new_scene_starts_with_the_start_view` in `crates/vibe-editor/tests/new_scene.rs` |
| 3 | `req_editor_170_an_opened_scene_is_seen_from_its_camera` in `crates/vibe-editor/tests/new_scene.rs`; `req_editor_170_the_camera_looks_from_a_place_along_a_direction` in `crates/vibe-editor/src/viewport.rs` |
| 4 | `req_editor_170_the_viewport_shows_the_sky_of_a_new_scene` in `crates/vibe-editor/tests/new_scene.rs` |

## Notes

[REQ-EDITOR-282](REQ-EDITOR-282.md) defines how later visits restore the views of a scene.
