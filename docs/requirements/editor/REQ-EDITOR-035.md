# REQ-EDITOR-035: At start the editor shows the project browser or reopens the last project

| Field | Value |
|---|---|
| ID | REQ-EDITOR-035 |
| Area | Editor |
| Priority | Medium |
| Status | Superseded |
| Source | Issue #74; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

When the editor starts it SHALL open the last project if the preference `project.auto_load_last_project` is on and that project opens, and otherwise SHALL show a new scene and the project browser.

## Rationale

The old interface does the same, but starts with no scene at all when no project opens, and when the last project fails to open it writes the reason only to the log. The egui editor started with an empty scene and could not open a project.

## Acceptance criteria

1. With `project.auto_load_last_project` off (the default), the editor starts with one new scene, as File > New Scene makes it (REQ-EDITOR-097), and the project browser.
2. With it on, and `project.last_project_path` naming a project that opens, the editor starts with that project open, as in REQ-EDITOR-031, and no dialog.
3. With it on and a last project that cannot be opened, the editor starts as in criterion 1, and the browser says why the project did not open.
4. The new scene at start, unchanged, is not asked about on exit (REQ-EDITOR-034).

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/dialogs.rs`, named `req_editor_035_*`, call `EditorShell::start`, as `window::run` does. `req_editor_005_window_presents_frames` in `crates/vibe-editor/tests/window.rs` runs it in a real window.

## Notes

Superseded by [REQ-EDITOR-200](REQ-EDITOR-200.md) (issue #792): without a project the editor no longer starts with a new scene behind the browser, but with the browser alone, as a welcome window.

The editor has no preferences dialog, in the old interface or here; `project.auto_load_last_project` is changed by editing the preferences file while the editor is closed.
