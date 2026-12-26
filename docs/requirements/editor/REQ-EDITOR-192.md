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
3. A project that fails to open posts the toast "Opening \<folder> failed" with the reason as its line and "Show in Console" to the line "Failed to open project: \<reason>" of the Console. One that fails in the background also shows the project browser with "Could not open \<folder>: \<reason>": as the welcome window when no project and no scene is open (REQ-EDITOR-200). A browser that started the opening waits for it, with a spinner and "Opening \<folder>…" in its footer.
4. Play started while a project was read in the background stops the opening, with the same toast.

## Verification

Tests named `req_editor_192_*` in `crates/vibe-editor/tests/dialogs.rs` for criteria 1 and 3 through the shell; `req_editor_031_a_project_that_cannot_open_is_reported_in_the_browser` in the same file. Criteria 2 and 4 are checked by inspection: no project of the tests takes half a second to read.
