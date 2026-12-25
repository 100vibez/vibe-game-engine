# REQ-EDITOR-282: Each scene keeps its view of the viewport, also when it is opened again

| Field | Value |
|---|---|
| ID | REQ-EDITOR-282 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | [Issue #748](https://github.com/100vibez/vibe-game-engine/issues/748); the Notes of [REQ-EDITOR-170](REQ-EDITOR-170.md), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/748#issuecomment-7897070096) |
| Crates | `vibe-editor` |

## Requirement

Each open scene SHALL have its own view of the viewport, for 3D and for 2D. A scene shown again SHALL show its view as the user left it, whether it comes back through a switch of tab, through opening it again, or after the editor is started again. The view of a scene with a file in the project SHALL be kept with the project's saved state of the user, not in the scene. A scene with no view kept SHALL be first seen from its active camera, or else with the start view of its mode.

## Rationale

The editor has one camera for the scenes seen in 3D and one for the scenes seen in 2D (`EditorSession::camera` and `other_camera`, `crates/vibe-editor/src/session/two_d.rs`). Neither is saved.
- **Tab switches.** A switch between two tabs of the same mode keeps whatever view the camera has, so the second scene is seen from where the user looked at the first.
- **Opening again.** A scene opened again is seen from its active camera again (REQ-EDITOR-170, criterion 3). That includes the active tab when the project opens with the scenes that were open (`crates/vibe-editor/src/session/open_scenes.rs`).
- **Scenes without a camera.** A scene without an active camera keeps the view of the scene before it.
- **Opening in 2D.** A scene that opens in 2D with a perspective camera takes the height of the 2D camera of whichever scene was seen before (`EditorSession::look_in_plane_from`).
- **What is saved.** The project's `.vibe/Saved/scene_views.json` keeps only the mode of each scene (REQ-EDITOR-148, ADR-0110).

A user who works on several levels goes back and forth between them. Each time, the user has to find again the place from which they were looking at the level, after every switch of tab and every restart.

The view is the user's, as the mode is (ADR-0110): it is not part of the level, and two users can look at one level from different places. It is therefore kept with the user's saved state of the project, and it never asks for a save.

## Acceptance criteria

1. **What a view is.**
   - **In 3D:** the focus point, the distance from it, the yaw and pitch from which the camera looks at it, and the projection: perspective, orthographic, or one of the six views along an axis (REQ-EDITOR-144). The pitch lies within ±90 degrees inclusive, so that Top and Bottom are kept exactly. An orthographic projection's height follows from the distance (REQ-EDITOR-144, criterion 2).
   - **In 2D:** the point of the plane in the middle of the picture, and the height of the plane shown (REQ-EDITOR-148).
   - **The range of the zoom.** Zooming keeps the distance between 0.5 and 500 units. With the vertical field of view of 45 degrees, the height shown at the focus point, and the height of an orthographic or 2D view, therefore lie between 0.41421 and 414.21 units (2 × distance × tan 22.5°). A view taken from outside the editor's camera, such as a camera of the scene, gets the closest height or distance within that range.
   - **Two views per scene.** A scene has a view for each mode, so switching a scene to the other mode and back gives back its view of that mode.
   - **Camera speed.** The speed (REQ-EDITOR-142) is not part of a view. It stays what the user chose across switches of tab, opening and new scenes.
   - **What changes a view.** Whatever moves the camera changes the view of the active scene only, in its current mode:
     - in 3D: orbit, pan, zoom, flight, the views along an axis, Focus and Home;
     - in 2D: pan, zoom, Focus and Home.
2. **Switching tabs.** Making another scene's tab active shows that scene with its view. Making the first tab active again gives back both of its views unchanged, whichever modes the two scenes are in. Opening a scene that is already open does the same as switching to its tab. "Unchanged" means:
   - the projection, and the label of its pill, are the same;
   - the focus point or the point in the middle of the plane, the distance and the height are each equal within 1e-5 of their size, but no tighter than 1e-5 of a unit;
   - the yaw and the pitch are equal within 1e-5 of a radian.
3. **Opening again.** A scene that was closed and is opened again shows the view it had when it was closed, in the mode it had, with its view of the other mode kept too. This holds:
   - however it is opened: from the Assets pane (REQ-EDITOR-018), the File menu, the recent files, or the list of scenes that were open when the project opens again;
   - after the project is closed and opened again;
   - after the editor quits and starts again, also for the tabs that are not active.
4. **The first visit.** A view that is not kept is made the first time the scene needs it.
   - **The mode.** A scene opened with no mode kept chooses its mode as REQ-EDITOR-148, criterion 6, says.
   - **Opened in 3D, with no 3D view kept.** The camera stands where the scene's active camera is and looks where it looks, in perspective (REQ-EDITOR-170, criterion 3).
     - Its focus point is the point 10 units ahead of the eye along that direction, and its distance is 10 units, as `OrbitCamera::look_from` makes it now. The zoom of the scene seen before is never taken over.
     - A camera that looks straight up or down is turned to the highest or lowest pitch that the orbit allows (90 degrees less 0.01 radian).
     - The first switch to 2D (below) and the first view along an axis then start from that focus point and distance. A view along an axis keeps them, and only turns the camera.
     - With no usable camera, the scene has the start view (REQ-EDITOR-170, criterion 1). This changes REQ-EDITOR-170, criterion 3, which now leaves the camera of the scene before; see Notes. A usable camera is the first enabled entity with an active `Camera`, a world transform and a direction of view that is not zero.
   - **Opened in 2D, with no 2D view kept.** The plane is shown around the place of the active camera (REQ-EDITOR-148, criterion 6). With an orthographic camera, the height is that camera's height, brought to the closest height within the range of the zoom: a camera that shows 1000 units gives 414.21, one that shows 0.1 gives 0.41421. With a perspective camera, the height is that of the 2D start view (REQ-EDITOR-148, criterion 2, says about 8.3): 8.28427 units, the height that the start distance of 10 units shows. With no usable camera, the scene has the 2D start view: the origin in the middle, 8.28427 units high. Heights are compared within the tolerance of criterion 2. The height never comes from another scene.
   - **Switched to 2D for the first time.** The plane is shown at the focus point of the scene's own 3D view, as high as that view shows its focus point: 2 × distance × tan 22.5° (REQ-EDITOR-148, criterion 3). The view used is the scene's 3D view at the moment of the switch. If the focus point and distance are unchanged since opening in 3D from a scene camera, this gives 8.28427 units around the point 10 units ahead of that camera. After a pan or a zoom in between, the switch uses the panned or zoomed view: zoomed out to a distance of 20 units, it shows 16.56854 units around the focus point.
   - **Switched to 3D for the first time,** for a scene that opened in 2D: the 3D view is that of a first opening in 3D, as above. It is not derived from the 2D view.
   - **A chosen projection.** Choosing Perspective, Orthographic or a view along an axis for a scene in 2D puts it into 3D with that projection (REQ-EDITOR-148, criterion 1). The projection chosen replaces the projection of the 3D view that comes back.
     - Perspective and Orthographic keep the focus point, the distance, the yaw and the pitch of that view.
     - A view along an axis keeps its focus point and distance, and turns the camera to look along the axis.
   - **Older saved state.** A file written before this requirement, which keeps only modes, is read: each scene opens in its kept mode and with the views of a first visit.
5. **New, untitled and Save As.**
   - **New scenes.** File > New Scene and File > New Empty Scene give the new scene the start view in 3D and no 2D view yet (REQ-EDITOR-170, criterion 2). The tab left keeps its views.
   - **Untitled scenes.** An untitled scene keeps its views while it is open. When it is saved to a file in the project, its views are kept for that file. Closing it without saving keeps nothing.
   - **Save As.** Save As keeps the views of the tab that is saved, active or not, for the new file, and the active tab's view does not change. The old file keeps the views that were kept for it before.
   - **A Save As that fails** keeps nothing for the new path and changes nothing kept.
6. **Play.** Play does not change the views kept for a scene. Stop gives back the camera from before Play, as it does now (`req_editor_001_stop_restores_scene_selection_and_camera`), and those are the views kept, also when the editor quits or the project closes during Play. Tabs cannot change during Play (REQ-EDITOR-036, criterion 5).
7. **Where the views are kept.**
   - **Only for files in the project.** The views of a scene with a file inside the project's folder are kept in the project's `.vibe/Saved` folder, under the key by which its mode is kept (REQ-EDITOR-148, criterion 1). An untitled scene, and a scene whose file is outside the project's folder, keep their views only while they are open, and nothing is written for them.
   - **Not in the scene.** No view is ever kept in a scene's file. A change of view does not mark the scene as changed, is not a step of undo and does not change the scene's document.
   - **When they are written.** The views of a scene are written no later than when its tab stops being the active one, when the scene is closed or saved, and when the project closes or the editor quits.
   - **One project only.** A view kept in one project is never used for a scene of another project, even one at the same relative path.
   - **Older editors.** An editor that knows only the modes (REQ-EDITOR-148) still reads the file, and opens each scene in its kept mode.
8. **Views that cannot be used.**
   - **Bad entries.** A kept view of one mode is ignored when, after a JSON file that can be read is parsed, it has:
     - a field that is missing or of the wrong type;
     - a number that is not finite as the camera holds it;
     - a distance or a height outside the range of the zoom (criterion 1), by more than the tolerance of criterion 2;
     - a pitch beyond ±90 degrees;
     - a projection that the editor does not know.

     The scene then gets that mode's view of a first visit. Its other mode's view, its mode, and the views of the other scenes still apply.
   - **A file that cannot be read** as JSON is ignored, with one warning in the log and no message to the user. Every scene then opens as on a first visit.
   - **Files that are gone.** The views kept for files that no longer exist are removed when the editor next writes the saved state.
   - **A new file at a kept path.** Saving a scene to a path replaces whatever views were kept for that path.
9. **Moves and renames.** When the editor moves or renames a scene file (REQ-EDITOR-276), the views kept for it follow to the new path, whether the scene is open or closed. A scene made later at the old path has no view kept.
   - **The mode compared.** Where REQ-EDITOR-276 compares the mode of the source with a stale entry at the destination, it uses the source's effective mode: the mode kept for it, else the one its file names, else 3D.
   - **A stale view at the destination.** Any view kept there is removed, and the views of the source, if it has any, take its place. A source with no views kept leaves the destination with none.
   - **No refusals.** A difference in views alone never refuses a move.

## Verification

The windowless tests below have the prefix `req_editor_282_` in
`crates/vibe-editor/tests/viewport_tools/scene_views.rs`. They use temporary
projects. Restart exercises the shell's exit persistence and opens a new
session with the same project files.

| Criterion | Test |
|---|---|
| 1–2 | `each_tab_keeps_its_views_and_shares_speed` checks all six axes, both modes, zoom, focus and a new scene. `tabs_and_projection_menu_restore_each_view` uses the tab bar and projection menu. |
| 3 | `restart_keeps_both_modes_and_the_active_tab` checks three tabs with the middle one active. `outside_files_and_other_projects_do_not_share_views` switches projects. |
| 4 | `first_visits_clamp_height_and_start_3d_at_the_eye`, `disabled_and_zero_direction_cameras_are_skipped`, `old_modes_round_trip_and_deleted_files_are_pruned` and `req_editor_170_an_opened_scene_is_seen_from_its_camera` in `crates/vibe-editor/tests/new_scene.rs`. |
| 5, 7 | `save_as_and_tab_switch_write_without_changing_the_document`, `save_as_replaces_both_old_views_at_the_destination`, the restart and project tests above and the old reader in `old_modes_round_trip_and_deleted_files_are_pruned`. |
| 6 | `quit_in_play_and_stop_keep_the_edit_view`. |
| 8 | `bad_views_are_ignored_one_by_one`, `unreadable_state_uses_the_scene_mode_and_first_view` and the pruning test above. |
| 9 | Pending the move operation in #1376. The tests of REQ-EDITOR-276 will cover source and stale destination views, effective modes and reuse of the old path. |

The native inspection remains open. An inspection of the running editor checks the same on a disposable project made from the Sun and Sky template:
- the scene of the template;
- a prepared 2D scene, with sprites and an orthographic camera, copied into the content folder (no template makes a 2D scene);
- a scene made with File > New Empty Scene, which has no entities and so no camera (REQ-EDITOR-098), saved to a file.

It switches between them, quits, starts again, and records screenshots of each tab before the quit and after the start.

## Notes

Keep one view per scene and mode with the existing zoom range. Decide the file format in a decision record at G3.

ADR-0148 extends the mode file
of ADR-0110 with one view per scene and mode. The zoom range is unchanged.
REQ-EDITOR-170 and REQ-EDITOR-148 now describe first visits and restoration.
REQ-EDITOR-276 criteria 5 and 6 cover the move rules for these views.

- **Not part of this requirement:**
  - keeping the camera speed across restarts;
  - views kept in the scene file or shared through version control;
  - bookmarks of several views for one scene;
  - views of scenes moved or deleted outside the editor, beyond criterion 8.
