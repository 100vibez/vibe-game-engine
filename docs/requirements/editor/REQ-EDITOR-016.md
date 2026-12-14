# REQ-EDITOR-016: The Assets pane shows the folders and files of the project's content folder

| Field | Value |
|---|---|
| ID | REQ-EDITOR-016 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #70; issue #47; issue #667; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Assets pane SHALL show the folders of the open project's content folder as a tree and, in a grid, the folders and files of the folder chosen in that tree.

## Rationale

The Assets pane is where the user finds the files of a project. The old interface shows them in one list; it leaves out every file of a type it does not know, so its Other filter is always empty (issue #47), and its list is only read again when a project is opened or a scene is saved.

## Acceptance criteria

1. With no project open, the pane says "No project is open" (REQ-EDITOR-134).
2. The tree starts at the project's first content folder (`Content/` in a project made by the editor), shown expanded; a folder with subfolders has an arrow that shows and hides them.
3. Clicking a folder in the tree shows its folders and files in the grid, and the breadcrumbs above the grid give its path from the content folder, read as "Content / Textures" (REQ-EDITOR-134).
4. The grid lists folders first, then files, each sorted by name with upper and lower case alike. Files of every type are listed; names that start with a dot, the asset registry's `.vmeta` files and the buffers of glTF models (REQ-EDITOR-130) are not. An empty folder shows "This folder is empty".
5. A double click on a folder in the grid shows that folder, and the tree is expanded down to it.
6. Refresh reads the content folder again, so that files added since are listed.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/assets/main.rs`, and tests of the scan without an interface in `crates/vibe-editor/src/shell/assets/tests.rs`, all named `req_editor_016_*`. That an empty folder shows "This folder is empty" (criterion 4) is checked by `req_editor_016_an_empty_folder_says_so` in `crates/vibe-editor/tests/assets/empty_grid.rs`.

## Notes

Only the first content folder is shown, as in the old interface; a project with several content folders shows the others nowhere. The folder is read when the project is opened and on Refresh; the pane does not watch it for changes. Which folders are expanded is kept for the run of the editor and is not saved.
