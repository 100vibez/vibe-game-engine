# REQ-EDITOR-191: A save that takes long is a task, and a save that fails is a toast and leaves the file as it was

| Field | Value |
|---|---|
| ID | REQ-EDITOR-191 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #753; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0073-import-save-and-open-as-tasks.md` |
| Crates | `vibe-editor` |

## Requirement

Save Scene, Save Scene As and Save Project SHALL write their files off the interface thread; a save that has not ended after half a second SHALL show as the task "Save" of the status bar, and a save that fails SHALL post an error toast with the file and the reason and SHALL leave the file as it was.

## Rationale

A save wrote each file on the interface thread with a call that empties the file before it writes it: a slow disk stopped the editor without a word, and a save that failed on a full disk lost the scene. A failure was a line in the Console only, often behind the Assets tab (ADR-0073).

## Acceptance criteria

1. A save that ends within half a second ends before the next frame, as before: `SaveOutcome::Saved` or `Failed`.
2. A save that has not ended after half a second gives `SaveOutcome::Saving`, is listed as "Save" at "Writing the files" with the files done of the planned and without Cancel, and is ended in the frame in which its files are written. A scene changed while it was written keeps its mark of unsaved changes.
3. A save that fails posts the toast "Save failed", with "\<file>: \<reason>" as its line and "Show in Console" to its line in the Console, which is "Failed to save scene \<name>: \<reason>" or "Failed to save project settings: \<reason>". The scene keeps its mark of unsaved changes.
4. A file is written beside its place under a hidden name and renamed onto it: a save that fails, for example on a full or read-only disk, leaves the file as it was and no hidden file beside it. A read-only file is not replaced. The reasons read "Access is denied", "The disk is read-only", "The disk is full", "The file is read-only" or "Its folder does not exist".
5. A save that is still writing when a scene is closed with Save, or when the editor exits after Save, is waited for, and its failure keeps the question.

## Verification

Tests named `req_editor_191_*`: in `crates/vibe-editor/src/session/saving.rs` for criterion 4; in `crates/vibe-editor/tests/save_failures.rs` for criteria 1 to 3 through the session and the shell, with a folder and a file that cannot be written. `req_editor_033_a_failed_save_is_reported_in_the_console` and `req_editor_034_a_save_that_does_not_happen_keeps_the_question` in `crates/vibe-editor/tests/save_dialogs.rs` for criteria 3 and 5. A save onto a disk image mounted read-only is checked by inspection of a screenshot of the editor.
