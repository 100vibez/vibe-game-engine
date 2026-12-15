# REQ-EDITOR-044: The active scene stays the same in play mode

| Field | Value |
|---|---|
| ID | REQ-EDITOR-044 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #120; issue #45 |
| Crates | `vibe-editor` |

## Requirement

While the editor is in play mode, playing or paused, it SHALL NOT create, open, activate or close a scene and SHALL NOT open or create a project, and SHALL say so when one of these is asked for.

## Rationale

Play keeps a copy of the scene it starts in, and Stop puts that copy back into the active scene, or keeps the changes of a Play in the Viewport and offers to take them back with that copy (REQ-EDITOR-262). If another scene became active meanwhile, Stop would overwrite that scene with the copy and leave the scene that was played with the changes of the play. The work in the overwritten scene would be lost without a question.

## Acceptance criteria

1. In play mode `EditorSession::new_scene` creates no scene and `EditorSession::open_scene` returns `false` and opens or activates none. Each adds a warning for the Console that names Play.
2. In play mode `EditorSession::open_project`, `EditorSession::switch_project` and `EditorSession::create_project` return `ProjectError::InPlayMode`, change nothing on disk or in the session, and add the same kind of warning.
3. `EditorSession::activate_scene` and `EditorSession::close_scene` refuse in play mode (REQ-EDITOR-036).
4. After Stop the scene that play started in holds what it held before Play, or the changes made during a Play in the Viewport (REQ-EDITOR-262); the other scenes are unchanged, and every operation above works again.

## Verification

Tests in `crates/vibe-editor/tests/play_mode.rs`, named `req_editor_044_*`, and `req_editor_036_the_active_scene_stays_in_play_mode` in `crates/vibe-editor/tests/scene_tabs.rs`.

## Notes

Every way to change the scene in the interface goes through these operations: the File menu, the scene tabs, a double click on a scene in the Assets pane, a scene dropped on the viewport, and the project dialogs. The menu items and the tabs are also shown disabled (REQ-EDITOR-036); the Assets pane and the viewport are not, so there the warning in the Console is the only answer.
