# REQ-EDITOR-202: A recent project that is gone is shown as missing and can be removed

| Field | Value |
|---|---|
| ID | REQ-EDITOR-202 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #792 |
| Crates | `vibe-editor` |

## Requirement

The project browser SHALL show a recent project whose folder no longer holds a project as missing, SHALL NOT open it, and SHALL let the user remove any project from the list of recent projects.

## Rationale

The editor dropped recent projects whose folder was gone when it started, without a word. A project on a drive that is not connected, or in a folder that was moved, vanished from the list, and the user could not tell what happened to it; a project that was still there could not be taken off the list at all.

## Acceptance criteria

1. The recent projects are no longer pruned when the editor starts.
2. A project whose folder holds no project file is shown with a grey picture, its name in `text.secondary`, a warning icon and "Missing" in `state.warning`, and its folder in `text.disabled`.
3. Open is disabled while it is selected; Enter or a double click on it says in the footer that no project is in its folder any more, and opens nothing.
4. Delete or Backspace, outside a text field, removes the selected project from the list; so do the button with the close icon at the right of a row (shown on the row under the pointer, the selected row and every missing row, named "Remove \<name> from the list") and Remove from List in the row's context menu. The list is saved at once; the project's folder is not touched.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/project_browser.rs`, named `req_editor_202_*`; criterion 1 by `req_editor_202_a_missing_project_stays_in_the_list` in `crates/vibe-editor/tests/session/projects.rs`. Criterion 2 by the screenshots of the pull request.
