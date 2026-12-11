# REQ-EDITOR-045: The scene cannot be changed in play mode, and Stop leaves it as it was before Play

| Field | Value |
|---|---|
| ID | REQ-EDITOR-045 |
| Area | Editor |
| Priority | Critical |
| Status | Verified |
| Source | Issue #45; issue #47; issue #124 |
| Crates | `vibe-editor` |

## Requirement

While the editor is in play mode, playing or paused, it SHALL refuse every change of the scene and SHALL say so. After Stop the scene SHALL hold what it held before Play, with the same unsaved state and the same undo history.

## Rationale

Stop puts back the scene as it was before Play. A change made during play was therefore dropped at Stop without a word, while its step stayed in the undo history and could be undone into a scene it no longer fitted. Stop also marked the scene as saved, so a scene with unsaved changes before Play could be closed afterwards with no question, and the changes were lost.

## Acceptance criteria

1. In play mode `EditorSession::execute_command`, `undo` and `redo` return `false` and change nothing. Every operation that changes the scene goes through them: creating, deleting, renaming, moving, pasting and duplicating entities, and changing their values.
2. A refused change adds a warning for the Console that names Play.
3. The selection can change in play mode; Stop puts back the selection of before Play.
4. After Stop the scene has unsaved changes exactly when it had them before Play.
5. After Stop the undo history is the one of before Play: Undo undoes the last step made before Play.
6. In play mode the fields of the Inspector are shown disabled, and so are Undo, Redo, Paste, Duplicate and Delete in the Edit menu and Create Empty in the Entity menu, with their shortcuts. Copy and Select All stay enabled.

## Verification

Tests in `crates/vibe-editor/tests/play_mode.rs`, named `req_editor_045_*`. That Stop puts back the selection of before Play (criterion 3) is checked by `req_editor_001_stop_restores_scene_selection_and_camera` in `crates/vibe-editor/tests/session/main.rs`.

**Not covered by a test yet (#474):** criterion 6: that Redo in the Edit menu and Create Empty in the Entity menu are disabled in play mode.

## Notes

Play runs no game systems yet, so nothing but the user could change the scene during play. Gizmo drags, dropped models and changes of the active scene are refused by REQ-EDITOR-025, REQ-EDITOR-030 and REQ-EDITOR-044. The Hierarchy is not shown disabled, because selecting is allowed; its rename, drag and context menu give the warning.
