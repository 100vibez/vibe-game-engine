# REQ-EDITOR-190: Import runs in the background as a task, can be cancelled, and ends with a toast

| Field | Value |
|---|---|
| ID | REQ-EDITOR-190 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #753; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0073-import-save-and-open-as-tasks.md` |
| Crates | `vibe-editor` |

## Requirement

Import SHALL copy its files off the interface thread as the task "Import" of the status bar, with its stage, the file it copies and the files done of the planned; SHALL stop when it is cancelled or the editor closes, leaving no file of it in the project; and SHALL end with a toast that says how it went.

## Rationale

Import copied each file on the interface thread (ADR-0050, Consequences): the editor drew nothing while it copied, a large import could not be stopped, and how it went was only a line in the Console. The design asks for all long work in the status bar, with a cancel, and for toasts that say how work ended (ADR-0070).

## Acceptance criteria

1. While an import runs, the panes, the menus and the toolbar take input; an import that has run for half a second is in the status bar as "Import", at "Counting the files" and then "Copying the files", with the name of the file it copies, its units as files done of the planned, a bar and a share that follow the bytes copied of the bytes planned (REQ-EDITOR-284), and "Cancel Import".
2. A source is moved into the folder of the import only once all its files are copied; until then its files are in a staging folder outside the content folders.
3. Cancel stops the copy within a piece of 1 MiB; nothing of the import is in the folder of the import or in the staging folder afterwards, the Console says that nothing was copied, and the toast "Import cancelled" says after how long.
4. When the editor closes while an import runs, the import stops, and nothing of it is left in the folder of the import or in the staging folder.
5. An import that is done posts a toast: success, "Import complete", "\<n> items copied into \<folder>" with "Show in folder" to that folder when every source was copied; a warning, "Imported \<n> of \<m> items", with the name and the reason of the first source that failed, when some failed; an error, "Import failed", when all failed. A warning and an error lead to the line of that source in the Console.
6. After an import that made something, the asset registry knows the new files, and the Assets pane reads its folder again and selects the first file made (REQ-EDITOR-133).

## Verification

Tests named `req_editor_190_*`: in `crates/vibe-editor/src/session/jobs.rs` for the reports and the cancel of a job; in `crates/vibe-editor/src/session/import/stage.rs` for a copy cancelled after two files, which leaves no file (criteria 2 and 3); in `crates/vibe-editor/src/session/import/tests.rs` for the task, the cancel, the closing of the editor during an import, and the toasts (criteria 1, 3, 4 and 5); `req_editor_133_*` in `crates/vibe-editor/tests/assets/import.rs` for criterion 6 through the shell. The look is checked by inspection of screenshots of the editor during an import into the demo project.
