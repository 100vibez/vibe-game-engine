# REQ-EDITOR-046: Autosave writes copies of the changed scenes, after its interval and not in play mode

| Field | Value |
|---|---|
| ID | REQ-EDITOR-046 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #45; issue #124 |
| Crates | `vibe-editor` |

## Requirement

When autosave is on, the editor SHALL write a copy of every scene that has unsaved changes and a file to a file of its own, off the interface thread, each time the autosave interval has passed, and SHALL NOT write to the scene file. A round SHALL start only when autosave is on and the editor is not in play mode; a round that started before Play ends as it would have (REQ-EDITOR-285).

## Rationale

Until issue #129 autosave saved the active scene to its own file. After that the user could no longer close the scene without the changes made so far, and autosave took the place of a decision that is the user's. A copy in a separate file protects against a crash and leaves the scene file to the user.

Until issue #124, with nothing saved yet in the run, the first check counted the interval as passed, so the first change was written at once.

## Acceptance criteria

1. A round starts only when it is on in the preferences and the editor is not in play mode; a round that started before Play ends as it would have.
2. A round writes one copy for each open scene that has unsaved changes and a file, active or not. A scene without a file, or without unsaved changes, gets none.
3. The copy is in the folder of the scene file, named with a dot before the file name and `.autosave` after it: `.level.vscene.autosave` for `level.vscene`.
4. The scene file is not written, and the scene keeps its unsaved changes.
5. The interval is counted from the last save of a scene by the user, Save Project counting as a save of each scene it writes, or the start of the last autosave round. When there was none, it is counted from the first check with autosave on. Before it has passed, nothing is written.
6. A round adds a message for the Console for each copy, and an error for each copy that could not be written.

## Verification

`req_editor_046_autosave_waits_a_whole_interval_and_not_in_play_mode` and `req_editor_046_the_first_change_is_not_saved_at_once` in `crates/vibe-editor/tests/play_mode.rs`; `req_editor_051_the_copy_is_next_to_the_scene_and_hidden` and `req_editor_051_every_changed_scene_with_a_file_gets_a_copy` in `crates/vibe-editor/tests/autosave.rs`. They call `EditorSession::autosave_if_due` with chosen times.

`req_editor_046_each_copy_is_reported_and_a_failed_one_is_an_error` in `crates/vibe-editor/tests/play_mode.rs` checks the messages of criterion 6, with a copy that cannot be written because a folder has its name.

## Notes

What happens to a copy afterwards is REQ-EDITOR-051; how autosave is turned on is REQ-EDITOR-052. Autosave is off by default.

A scene that was never saved has no folder for a copy and is not autosaved. The name starts with a dot so that the Assets pane, which leaves such names out, does not list the copies.
