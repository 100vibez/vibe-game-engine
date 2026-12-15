# REQ-EDITOR-144: The viewport draws in perspective or orthographic projection, and has views along the axes

| Field | Value |
|---|---|
| ID | REQ-EDITOR-144 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #668; `docs/editor/design.md`, "Viewport"; issue #791 |
| Crates | `vibe-editor` |

## Requirement

The camera of the viewport SHALL have a perspective or an orthographic projection, and the projection menu of the viewport SHALL choose between them and offer the views Top, Bottom, Front, Back, Right and Left, each orthographic and along its axis. The picture of the engine, the grid, the markers, the gizmo and picking SHALL all use the same projection.

## Rationale

Laying out a level, lining up walls and checking heights is done in orthographic views along the axes, where distance does not change size. The editor had only perspective.

## Acceptance criteria

1. The projection pill shows "Perspective", "Orthographic", or the name of the view along an axis when the camera is orthographic and looks exactly along it.
2. Orthographic projection shows the same height of the scene at the focus point as perspective did: the height is twice the distance times the tangent of half the field of view, so switching does not jump in size. The wheel and Alt with the right button change that height as they change the distance.
3. Choosing Top, Bottom, Front, Back, Right or Left makes the projection orthographic and turns the camera to look along that axis (REQ-EDITOR-143, criterion 3).
4. In orthographic projection the camera stands 20 units behind its distance, so that what is up to 20 units nearer than its distance from the focus point is not cut off by the near plane. (It is not further back: an orthographic camera sees through the air between the surfaces and its plane (REQ-RND-055, criterion 5), so a camera far back would show the haze of air that a perspective view from the same distance does not have. The shadows no longer limit it: REQ-RND-058.)
5. The engine's picture is drawn with the projection of the camera (REQ-EDITOR-068), and the grid, the markers, the gizmo and a click (REQ-EDITOR-024) agree with it: a click on a cube in an orthographic view selects it, and the gizmo of a selected entity can be dragged.
6. The Top view of a floor in a new scene has the light of the same floor seen straight down in perspective from the same distance of 15 m, within 2 % in the sun and 5 % in the shadow of a box. Without the air of the sky, it has that light from 15 m and from 150 m: what a perspective view shows depends on its distance, what an orthographic view shows only on the air in front of it.

## Verification

Unit tests `req_editor_144_*` in `crates/vibe-editor/src/viewport.rs` check the projection and the views. Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/camera.rs` choose the views in the menu, and select and drag in an orthographic view. The GPU test `req_editor_144_an_orthographic_picture_is_the_one_that_a_game_draws` in `crates/vibe-editor/tests/viewport_renderer/view.rs` compares the picture with that of a game whose camera has the same orthographic projection. Criterion 6: `req_editor_144_an_orthographic_view_has_the_light_of_perspective` in the same file.

The test measures the light of the same square of floor, 1 m on a side, in every view: the mean of the pixels that show it, each counted by the part of it that the square covers. A fixed number of pixels would not measure the same floor: one pixel shows 3.5 cm of it in perspective from 15 m and 35 cm in the Top view from 150 m, and the light in the shade of the box changes by up to a tenth in a metre, because the light that bounces is measured in probes 2.5 m apart and rises towards the lit edges of the shadow and towards the box. With 5 by 5 pixels around the place, the Top view from 150 m measured a square of 1.7 m against one of 17 cm in perspective, and found the shade 4.9 to 5.0 % lighter while each place took the light of four probes, and 2.0 % lighter with eight (REQ-RND-063) (issue #835). On the same square it is 1.8 and 1.6 % lighter, and from 15 m 0.8 and 1.2 %. The sun shadow is not the cause: the place lies in the finest cascade in both projections, 1.5 m inside the edges of the shadow, where the filter of 3 texels of 8 mm reaches no lit texel, and with only the light of the sky the Top views from 15 m and from 150 m have the same shade. The 5 % stands: it leaves room for the step of one value of 8 bits, which is 3 % of a shade this dark.
