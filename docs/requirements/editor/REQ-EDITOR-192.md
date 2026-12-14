# REQ-EDITOR-192: Opening a project that takes long is a task, and a project that fails to open is a toast

| Field | Value |
|---|---|
| ID | REQ-EDITOR-192 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #753; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0073-import-save-and-open-as-tasks.md` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL read a project and scan its content off the interface thread when it opens it; an opening that has not ended after half a second SHALL show as the task "Open Project" of the status bar, which can be cancelled, and a project that fails to open SHALL post an error toast with the reason.

## Rationale

A project was read and its content scanned on the interface thread: a large project stopped the editor at its start with nothing on the screen, and a project that did not open said so only in the Console and, when the browser opened it, in the browser (ADR-0073).

## Acceptance criteria

1. A project that is read within half a second opens before the next frame, as before.
2. A project that is not read after half a second is listed as "Open Project", at "Reading the project" and then "Scanning the assets", with "Cancel Open Project"; the open scenes stay until it is read, and are then replaced as for an opening at once. Cancel leaves the open project as it is.
3. While a project opens in the background in place of the open scenes, the scenes are read-only, so that no change is made that the opening would throw away: every change of a scene, undo, redo, a new or opened scene, closing or activating a scene and the recovery of an autosaved copy are refused with a line in the Console; the Hierarchy, the Inspector and the tools of the Viewport are disabled, the scene tabs are faded and the gizmo is hidden; the stage of the task ends with "the scenes are read-only". When the opening fails or is cancelled, the scenes are as they were, with their changes, and editable again.
4. A project that fails to open posts the toast "Opening <folder> failed" with the reason as its line, each cause said once (for example "TOML parse error at line 2, column 9: unclosed table, expected `]`"), and "Show in Console" to the line "Failed to open project: <reason>" of the Console. One that fails in the background also shows the project browser with "Could not open <folder>: <reason>", and an empty scene when none is open.
5. Play started while a project was read in the background stops the opening, with the same toast.

## Verification

Tests named `req_editor_192_*` in `crates/vibe-editor/tests/dialogs.rs` for criteria 1 and 4 through the shell; `req_editor_031_a_project_that_cannot_open_is_reported_in_the_browser` in the same file. `req_editor_192_*` in `crates/vibe-editor/tests/project_switch.rs` for criteria 2 and 3: a named pipe in place of a `.vmeta` file makes the scan of a project wait, an edit during the opening is refused and nothing is lost, the shell disables the scenes, and after a cancel the scenes are editable. The text of a parse error is checked in `crates/vibe-assets/src/project/descriptor/tests.rs`. Criterion 5 is checked by inspection.
