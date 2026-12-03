# REQ-EDITOR-046: Autosave waits for its interval and does not save in play mode

| Field | Value |
|---|---|
| ID | REQ-EDITOR-046 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #45; issue #124 |
| Crates | `vibe-editor` |

## Requirement

When autosave is on, the editor SHALL save the active scene to its file only after the autosave interval has passed since the last save, or since the first check when nothing was saved yet, and SHALL NOT autosave in play mode.

## Rationale

With autosave on and nothing saved yet in the run, the first check counted the interval as passed, so the first change of an opened scene was written to its file at once. The user could no longer close the scene without that change.

## Acceptance criteria

1. Autosave saves only when it is on in the preferences, the editor is not in play mode, and the active scene has unsaved changes and a file.
2. The interval is counted from the last save of a scene, by the user or by autosave. When nothing was saved yet, it is counted from the first check with autosave on.
3. Before the interval has passed, the scene file is not written.
4. A successful autosave leaves the scene without unsaved changes and adds a message for the Console.

## Verification

`req_editor_046_autosave_waits_a_whole_interval_and_not_in_play_mode` and `req_editor_046_the_first_change_is_not_saved_at_once` in `crates/vibe-editor/tests/play_mode.rs`. They call `EditorSession::autosave_if_due` with chosen times.

## Notes

Autosave still writes to the scene file itself; whether it should write to a separate file instead is an open decision. Nothing in the editor calls `autosave_if_due` since the old interface was removed (issue #144): the editor does not autosave until that decision is made (issue #129). Autosave is off by default.
