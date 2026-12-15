# REQ-EDITOR-040: The menu bar holds the actions of the editor

| Field | Value |
|---|---|
| ID | REQ-EDITOR-040 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #47; issue #73; issue #545; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL offer its actions in the menus File, Edit, Entity, Window and Help, SHALL show an item disabled while its action can do nothing, and SHALL show next to an item the keyboard shortcut of its action.

## Rationale

A menu item that does nothing when clicked gives no feedback. In the old interface most items are always enabled, the Window items for Inspector, Hierarchy and Assets only write to the log, Create Cube, Sphere and Plane create an empty entity with that name, and the Help links point to a repository that is not this one. Those items are not ported as they were.

## Acceptance criteria

1. File has: New Project, Open Project, Open Recent Project, Save Project, Build, Run Build, New Scene, New Empty Scene (REQ-EDITOR-098), Open Scene, Open Recent Scene, Save Scene, Save Scene As, Close Scene, and Quit Vibe Editor on macOS or Exit elsewhere (REQ-EDITOR-255).
2. Edit has: Undo, Redo, Copy, Paste, Duplicate, Delete and Select All. Entity has Create Empty. Help has About Vibe Editor.
3. Undo and Redo are disabled when there is nothing to undo or redo. Copy, Duplicate and Delete are disabled when no entity is selected. Paste is disabled when nothing is copied.
4. Save Project is disabled when no project is open. Save Scene, Save Scene As, Close Scene, Select All and Create Empty are disabled when no scene is open.
5. Open Recent Scene lists up to 10 scene files opened or saved last, newest first, by file name, and opens the one clicked. It is disabled when there is none.
6. Select All selects every entity of the active scene. Copy, Paste, Duplicate and Delete act on the selected entities as the context menu of the Hierarchy does (REQ-EDITOR-010).
7. Save Project and About Vibe Editor report in the Console; About shows the Console when it is hidden.
8. An item with a shortcut (REQ-EDITOR-041) shows it at its right side.
9. The picture of the open File menu matches a stored snapshot.
10. Save Project asks for a file, with the file dialog of Save Scene As (REQ-EDITOR-033), for each open scene that has unsaved changes and no file, except an untitled scene that holds nothing (REQ-EDITOR-034), and saves the scene there. A scene whose dialog is cancelled keeps its changes and is counted in the report as needing Save As; the other scenes are saved.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/menus.rs`, named `req_editor_040_*`. The project and scene file items are verified by REQ-EDITOR-031 to REQ-EDITOR-035 and Close Scene by REQ-EDITOR-039. The snapshot is `tests/snapshots/file_menu.png`. The limit of 10 scenes and their order in criterion 5 are checked by the unit test `test_recent_files_capped_at_10` in `crates/vibe-editor/src/preferences/tests.rs`.

`req_editor_040_select_all_and_create_empty_need_a_scene` and `req_editor_040_about_shows_the_console_when_it_is_hidden` check criteria 4 and 7. `req_editor_040_save_project_asks_for_a_file_for_each_new_scene_with_changes` checks criterion 10.

## Notes

Before #545, Save Project skipped every scene with no file and only counted it in the report, so the scene that a new project opens with was not saved. The Window menu is REQ-EDITOR-042. The layout presets (Standard, Wide Viewport, Debug) are REQ-EDITOR-066. The shortcut texts in the snapshot are those of Linux and Windows.
