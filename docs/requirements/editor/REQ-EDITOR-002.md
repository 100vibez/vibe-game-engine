# REQ-EDITOR-002: The editor shows its panels as docked panes under a menu bar

| Field | Value |
|---|---|
| ID | REQ-EDITOR-002 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | `docs/decisions/ADR-0002-editor-ui-toolkit.md`; issue #67 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL show a menu bar and its panels (Hierarchy, Viewport, Inspector, Assets and Console) as docked panes, each with a titled tab, and SHALL restore the default arrangement on request.

## Rationale

The old interface arranges its panels in a fixed split tree: only the split ratios change, stacked tabs are drawn but cannot be clicked, and panels cannot be moved. ADR-0002 replaces it with a docking layout in which every pane can be dragged by its tab.

## Acceptance criteria

1. With the default arrangement, the five panes and their titles are present: Hierarchy on the left, Inspector on the right, and between them the Viewport above a tab group of Assets and Console.
2. Clicking the tab of a pane in a tab group shows that pane and hides the other.
3. Window > Reset Layout brings back the default arrangement.
4. The menu bar has the menus File, Edit, Entity, Window and Help; an item that cannot act is disabled (Undo with nothing to undo, Create Empty with no scene).
5. A menu item acts on the editor's state: Entity > Create Empty adds an entity, Edit > Undo removes it, File > New Scene opens a scene, File > Exit asks the window to close (after the question of REQ-EDITOR-034 when a scene has unsaved changes).
6. The picture of the default arrangement matches a stored snapshot.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/shell.rs`, named `req_editor_002_*`. They find widgets by their accessible name and need no window. The snapshot is `tests/snapshots/default_layout.png`. The Help menu of criterion 4 is checked by `req_editor_040_save_project_and_about_report_in_the_console` in `crates/vibe-editor/tests/menus.rs`.

## Notes

The Inspector is stated by REQ-EDITOR-011 to REQ-EDITOR-015 and the Assets pane by REQ-EDITOR-016 to REQ-EDITOR-020, and the tools of the Viewport pane by REQ-EDITOR-024 to REQ-EDITOR-030. The project and scene entries of the File menu and their dialogs are described by REQ-EDITOR-031 to REQ-EDITOR-035. The scene tabs, the menus and the shortcuts are described by REQ-EDITOR-036 and REQ-EDITOR-039 to REQ-EDITOR-043. Dragging a pane to another place is provided by `egui_tiles` and has no test of its own here. The layout is saved and restored between runs by REQ-EDITOR-037 and REQ-EDITOR-038.
