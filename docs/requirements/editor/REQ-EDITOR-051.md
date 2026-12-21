# REQ-EDITOR-051: An autosaved copy is removed with its scene, or offered when the scene is opened again

| Field | Value |
|---|---|
| ID | REQ-EDITOR-051 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #129 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL remove the autosaved copy of a scene when the scene is saved or closed, and SHALL offer a copy that it finds when it opens a scene, to put the copy's content into the scene or to remove the copy.

## Rationale

A copy has a use only when the editor did not end in order: after a crash, or when the machine went down. When the user saved the scene, or closed it and chose not to save, the copy holds nothing the user wants. A copy that is still there when the scene is opened holds changes that were never saved, and only the user can say whether they are wanted.

## Acceptance criteria

1. Saving a scene, with Save or Save As, removes its copy. So does Save Project, for each scene it writes.
2. Closing a scene removes its copy. So does opening or creating a project, which closes the open scenes, and an exit of the editor that the user confirmed.
3. When a scene is opened from its file and a copy exists whose content differs from the file, the editor asks, naming the scene, and offers Recover and Discard. The scene shows the content of its file meanwhile.
4. Recover replaces the content of the scene with the copy's. The scene then has unsaved changes and an empty undo history. The copy stays until the scene is saved or closed.
5. Discard removes the copy and leaves the scene as its file has it.
6. A copy whose content equals the file is removed without a question. A copy that cannot be read as a scene is not offered and is left where it is.
7. No shortcut works while the question is open, as for the other dialogs (REQ-EDITOR-041).

## Verification

Tests in `crates/vibe-editor/tests/autosave.rs`, named `req_editor_051_*`: with the session alone for the rules, and with `egui_kittest` for the question (`req_editor_051_the_shell_asks_and_recovers`, `req_editor_051_the_shell_discards`).

`req_editor_051_creating_a_project_removes_the_copy` checks that creating a project removes the copy, and `req_editor_051_save_as_removes_the_copy_of_the_old_file` that Save As removes the copy of the file the scene had before (#488).

## Notes

The question has no Cancel: an unanswered copy would be replaced by the next autosave of the scene. The session operations are `recoverable_scene`, `recover_autosave`, `discard_autosave` and `remove_autosaves`. The copy is not compared by time with the scene file; a scene file changed outside the editor after the copy was written is still asked about. Closing the window while the question about unsaved changes is cancelled removes nothing.
