# REQ-EDITOR-048: The window title names the project and the active scene

| Field | Value |
|---|---|
| ID | REQ-EDITOR-048 |
| Area | Editor |
| Priority | Low |
| Status | Verified |
| Source | Issue #141; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The title of the editor's window SHALL name the editor, the open project and the active scene, and SHALL mark a scene that would lose changes if it were closed.

## Rationale

The title is what the task bar and the window switcher show. With several editors open it tells them apart, and the mark shows unsaved work without bringing the window to the front.

## Acceptance criteria

1. With no project and no scene the title is `Vibe Editor`.
2. The name of the open project and the name of the active scene follow, each after ` - `: `Vibe Editor - <project> - <scene>`. A part that does not exist is left out.
3. The scene name is followed by `*` while closing the scene would lose changes, by the rule of the mark on its tab (REQ-EDITOR-036).
4. The window gets a new title when the text changes.

## Verification

`req_editor_048_the_title_names_the_project_and_the_active_scene` in `crates/vibe-editor/tests/status.rs` checks `EditorShell::window_title`.

Criterion 4 is checked by the window trial `req_editor_048_the_window_shows_the_title_of_the_project_and_the_scene` in `crates/vibe-editor/tests/window.rs`: it opens a project, runs the window and compares the title that the window reports at the end of the run (`RunReport::window_title`) with the one that names the project and the scene. The project is a new one, so the scene is its start scene `Main`, which it opens (REQ-EDITOR-203). The window starts with the title `Vibe Editor`, so the trial fails when the window does not apply the new one. X11 and Wayland do not report the title of a window, so there the trial cannot compare it (#494).

## Notes

The old interface marks a new scene that holds nothing; here it is not marked, as on its tab.
