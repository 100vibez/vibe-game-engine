# REQ-EDITOR-148: The viewport has a 2D mode for each scene, with a camera, a grid, a gizmo and picking in the plane of X and Y

| Field | Value |
|---|---|
| ID | REQ-EDITOR-148 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #631; issue #855 (second review, item 6); `docs/decisions/ADR-0014-2d-games.md`, decision 8; `docs/decisions/ADR-0080-the-2d-mode-of-the-viewport.md` |
| Crates | `vibe-editor` |

## Requirement

Each scene SHALL be seen in the viewport in 3D or in a 2D mode, kept as a view of the user and not as a change of the scene. In the 2D mode the camera SHALL be orthographic, look along -Z, and move and zoom in the plane of X and Y without turning; the grid SHALL lie in that plane; the gizmo SHALL move in X and Y, turn about Z and scale X and Y; and a click SHALL select a sprite anywhere in the rectangle in which the engine draws it, in either mode.

## Rationale

A 2D game uses the same world, transform and frame as a 3D game (ADR-0014): sprites lie in the plane of X and Y and are seen from +Z, and z is their depth. The viewport had only the orbit camera and the views along the axes. The Front view looks along -Z, but the camera orbits away from it at the first drag, the gizmo has handles that point at the camera, and a sprite, which has no mesh, had a marker at its anchor and could only be clicked there.

## Acceptance criteria

1. **The switch.** The menu of the projection has an item 2D, after the views along the axes; it is shown as chosen, and the pill shows "2D", while the active scene is in the 2D mode. Choosing it puts the active scene into the 2D mode; choosing Perspective, Orthographic or a view along an axis puts it into 3D with that projection. A switch is a view of the user (ADR-0110): it does not change the scene's document, does not mark the scene as changed and is not a step of undo. It is kept with the open scene and, for a scene with a file in the project, in `scene_views.json` of the project's `.vibe/Saved` folder by the scene's path. When the pane is narrow, the View menu has the same items.
2. **The camera and the grid.** In the 2D mode the camera is orthographic and looks along -Z, with +X to the right and +Y up. A drag with the middle button, with the right button, or with Alt and the left button pans so that the point of the plane under the pointer follows it; the wheel zooms around the point under the pointer, and Alt with the right button zooms. Nothing turns the camera: the axis gizmo and the camera speed are not shown, and the right button does not fly. Home puts the camera where the 2D mode starts: the origin in the middle, about 8.3 units of the plane high (8.28427 at distance 10). Focus (F) brings the selection into view and keeps the focus point on the plane Z = 0. A model dropped from the Assets pane lands where the pointer meets the plane Z = 0. The grid lies in the plane of X and Y, the X axis red and the Y axis green (REQ-EDITOR-180).
3. **Two cameras per scene.** Each scene keeps one view per mode. Returning to a tab or mode restores its view. The first switch from 3D to 2D uses the scene's current focus point and the height shown there. The first switch from 2D to 3D uses the scene camera or the start view. A new scene starts in 3D with no 2D view yet (REQ-EDITOR-282).
4. **Picking sprites.** A click selects an entity with a visible `Sprite` anywhere in the rectangle in which the engine draws the sprite: the part of the picture (`rect`, or the size of the whole picture, read from its file; one pixel without a picture), divided by its pixels per unit, placed by its anchor, and moved, turned, scaled and mirrored by the world transform of the entity. Transparent pixels of the picture count. Where rectangles overlap, the sprite that is drawn in front is selected: the one whose entity is nearest along the view, and of two at the same depth the later in the scene. The sprite is drawn in that rectangle, a selected sprite is marked by that rectangle in the colour of the selection, and Focus fits that rectangle. A sprite has no marker.
5. **The gizmo.** In the 2D mode the Move tool has the arrows of X and Y and a square in the middle that moves in the plane; the Rotate tool has only the ring about Z; the Scale tool has the handles of X and Y and the square in the middle, which scales X and Y together: a drag to the right by the length of a handle doubles them, within the factors 0.1 to 10. No handle changes z or the scale of z. Snapping (REQ-EDITOR-141) applies.
6. **Opening.** A scene opens in the mode kept for it; a scene with none kept opens in the mode that its file names (the value `"2d"` of the key `editor_view` in its `metadata`, which the editor reads and no longer writes), and else in 3D. A scene opening in 2D without a kept 2D view centres the plane on its usable active camera or the origin. Its orthographic height is clamped to the editor zoom range. A perspective camera or no usable camera gives the start height (REQ-EDITOR-282, criterion 4). Each tab is shown in the mode of its scene.
7. **Play.** During Play the mode cannot change: the items of the menu are disabled for a scene in 2D, and the 2D item for every scene.

## Verification

Interaction tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/two_d.rs` and `two_d_sprites.rs`, which need no GPU and run with each pull request; GPU tests in `crates/vibe-editor/tests/viewport_renderer/two_d.rs`, which run every two hours on `develop`; unit tests in `crates/vibe-editor/src/viewport/two_d.rs`, `src/session/two_d.rs` and `src/shapes/sprite.rs`. All are named `req_editor_148_*`.

| Criterion | Tests |
|---|---|
| 1 | `the_projection_menu_switches_and_keeps_the_3d_camera`, `the_menu_shows_the_2d_mode_as_chosen`, `the_view_menu_of_a_narrow_pane_switches`, `the_mode_is_a_view_of_the_user` |
| 2 | `the_camera_looks_along_minus_z_with_x_right_and_y_up`, `a_pan_keeps_the_point_under_the_pointer`, `a_zoom_keeps_the_point_under_the_pointer`, `the_camera_of_the_2d_mode_resets_to_its_start`, `drags_pan_in_the_plane`, `the_wheel_zooms_around_the_pointer`, `focus_shows_the_rectangle_of_a_sprite_in_the_plane`, `a_dropped_model_lands_on_the_plane`, `the_grid_lies_in_the_plane_of_x_and_y` (unit and GPU), `req_editor_282_first_visits_clamp_height_and_start_3d_at_the_eye` |
| 3 | `switching_keeps_each_camera_as_it_was`, `the_first_2d_view_shows_the_plane_at_the_focus_point`, `the_projection_menu_switches_and_keeps_the_3d_camera`, `a_scene_opens_in_its_mode_and_each_tab_has_its_own`, `req_editor_282_each_tab_keeps_its_views_and_shares_speed` |
| 4 | `the_rectangle_has_the_size_of_the_part_and_its_anchor`, `the_rectangle_follows_rotation_scale_and_mirror`, `a_sprite_that_is_not_drawn_has_no_rectangle`, `the_size_of_a_picture_is_read_from_its_file`, `a_click_selects_a_sprite_by_its_rectangle`, `where_sprites_overlap_the_one_in_front_is_selected`, `the_whole_picture_counts_also_where_it_is_transparent`, `focus_shows_the_rectangle_of_a_sprite_in_the_plane`; GPU: `a_sprite_is_drawn_in_the_rectangle_that_a_click_hits`, `a_selected_sprite_is_marked_by_its_rectangle` |
| 5 | `the_gizmo_moves_in_the_plane`, `the_gizmo_turns_and_scales_in_the_plane` |
| 6 | `a_scene_opens_in_its_mode_and_each_tab_has_its_own`, `a_kept_mode_wins_over_the_file`, `the_mode_is_kept_for_the_next_opening`, `req_editor_282_first_visits_clamp_height_and_start_3d_at_the_eye` |
| 7 | `the_mode_does_not_change_during_play` |

The per-scene changes to criteria 2, 3 and 6 are also exercised by the tests of [REQ-EDITOR-282](REQ-EDITOR-282.md) in `crates/vibe-editor/tests/viewport_tools/scene_views.rs`.

## Notes

- Why transparent pixels count is decided in ADR-0080; where the mode is kept, in ADR-0110, which replaces ADR-0080's choice of the scene file.
- The camera of the 2D mode stands 20 units in front of its distance from the plane, as every orthographic view of the editor (REQ-EDITOR-144, criterion 4), so what is more than about 20 units in front of the plane Z = 0 can be cut off. It can stand farther back once the cascades of the sun's shadows follow an orthographic view (#706). What the picture shows around the sprites, a sky and its horizon or a plain colour, and how sprites are exposed and tone mapped, are the scene's and the project's render settings, not the mode's.
- A tile painter (ADR-0014, decision 8) and a single angle in place of a quaternion in the text of a transform (decision 7) are not part of this requirement.
