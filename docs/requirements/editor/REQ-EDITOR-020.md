# REQ-EDITOR-020: The Assets pane has a context menu for the file or folder under the pointer

| Field | Value |
|---|---|
| ID | REQ-EDITOR-020 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #70; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

A right click in the grid, the list or the folder tree of the Assets pane SHALL open a menu whose items act on the file or folder under the pointer, or on the folder shown when the pointer is over empty space, and SHALL offer only items that work.

## Rationale

In the old interface the asset context menu is never shown: a right click only writes to the log what the menu would offer (issue #47). The items it would offer include Reimport, Rename and Delete, which were not implemented then.

## Acceptance criteria

1. A right click on a file that is not selected selects it.
2. The menu of a file or a folder has Copy Path and Show in File Manager. That of a scene file or a folder has Open too, that of a folder New Folder (REQ-EDITOR-300), and that of an asset Rename (REQ-EDITOR-276), Duplicate (REQ-EDITOR-301) and Delete (REQ-EDITOR-302). Open does what a double click does (REQ-EDITOR-016, REQ-EDITOR-018).
3. Copy Path puts the full path of the file or folder on the system clipboard.
4. Show in File Manager opens the system's file manager on the folder itself, or on the folder that holds the file.
5. The menu of the empty space has New Folder, Refresh and Show in File Manager, all for the folder shown.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/assets/context_menu.rs`, and `req_editor_020_file_manager_opens_the_folder_of_a_file` in `crates/vibe-editor/src/shell/assets/tests.rs`, all named `req_editor_020_*`. The tests check that Show in File Manager is offered and which folder it opens, but do not start the file manager.

## Notes

Delete and Reimport are left out until they are implemented. The file manager is started with the `open` crate, which uses the desktop's default program for folders.
