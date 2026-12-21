# REQ-EDITOR-157: A marker is smaller and fainter far away, dimmed behind the scene, and under the gizmo

| Field | Value |
|---|---|
| ID | REQ-EDITOR-157 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #850 (second user review of the editor); ADR-0101 |
| Crates | `vibe-editor` |

## Requirement

The viewport SHALL draw a marker smaller and fainter with its distance from the camera, SHALL dim a marker where the scene hides it, and SHALL draw the transform gizmo over the markers, so that a marker never hides the gizmo's centre.

## Rationale

The markers had a radius of 11 points at any distance and were drawn at full strength through walls, so a far crowd of them covered the picture and the lamps of a room behind a wall looked as if they were in front of it. The editors of shipped engines draw such icons smaller with distance, fade them far away, and test them against the depth of the scene.

## Acceptance criteria

1. At medium size (REQ-EDITOR-158) a marker has its full size, a disc of 11 points (REQ-EDITOR-147), up to 5 m from the camera; it gets smaller up to 45 m, where it has 55 % of the full size, and keeps that size further away. The icon and the rings follow the disc; the rings stay at least three quarters of their width.
2. In perspective, a marker fades from 35 m and is neither drawn nor under the pointer from 70 m. In orthographic projection the size follows the distance of the focus point, never below 75 % of the full size, and markers do not fade.
3. A disc must overlap the picture by positive area to enter the list. At an edge, keep it in the list alone if it cannot be drawn whole with its rings and clearance (REQ-EDITOR-286).
4. Where the depth of the picture shows the scene nearer than a marker by more than 5 cm and 1 % of the distance, at five points of its disc (the centre and four points at 60 % of its radius), the marker is dimmed by the share of those points, to 35 % of its opacity when all are hidden; occlusion alone never removes it. The depth is that of what hides (REQ-EDITOR-071): transparent things do not dim a marker. It is measured again when the camera, the scene, the size of the picture or the markers change, and the pane uses it from the frame after.
5. Without the depth of a picture (no renderer, as in tests of the pane alone), no marker is dimmed.
6. The gizmo is drawn after the markers; a disc covering the centre, including its outline, suppresses the entire target or stack (REQ-EDITOR-286). A drag that starts on a handle of the gizmo over a marker moves the selection and does not select the marker.

## Verification

Unit tests `req_editor_157_*` in `crates/vibe-editor/src/shell/viewport/markers/look.rs` (criteria 1, 2 and the opacity of criterion 4) and in `crates/vibe-editor/src/window/marker_depth.rs` (that a point of the depth is as far as the marker it shows, and that a marker behind the camera is not measured). Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/markers.rs`: `req_editor_157_a_far_marker_is_smaller_and_a_very_far_one_is_not_drawn` (criteria 1 and 2) and `req_editor_157_a_marker_on_the_gizmo_does_not_take_its_click` (criterion 6); `req_editor_071_an_entity_without_a_mesh_has_a_marker` in `crates/vibe-editor/tests/viewport_tools/overlays.rs` measures the disc in the picture. Criterion 3 is checked by `req_editor_286_edges_tangency_and_hit_only_painted_rings` in `crates/vibe-editor/src/shell/viewport/markers/tests.rs` and the clearance tests in `crates/vibe-editor/tests/viewport_tools/clearance.rs`. Criterion 4 on a GPU: `req_editor_157_the_marker_behind_a_wall_is_found_hidden` in `crates/vibe-editor/tests/viewport_renderer/overlays.rs`, a lamp behind a wall, one in front of it and one beside it. The look is judged by eye on screenshots of the real editor with the demo's Courtyard and Room.

## Notes

How the depth is read is ADR-0101. The markers are drawn with the egui painter, before the scene is drawn; the depth is read after, without waiting for the GPU, so a marker is dimmed one or two frames after the camera stops.
