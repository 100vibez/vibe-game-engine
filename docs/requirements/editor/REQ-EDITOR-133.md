# REQ-EDITOR-133: Import copies files into the folder that the Assets pane shows

| Field | Value |
|---|---|
| ID | REQ-EDITOR-133 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #667; `docs/editor/design.md`, "Assets"; `docs/decisions/ADR-0050-import-copies-into-the-content-folder.md` |
| Crates | `vibe-editor` |

## Requirement

Import in the toolbar of the Assets pane, and a drop of files on the editor's window, SHALL copy the chosen files and folders into the folder that the pane shows, without overwriting a file, and SHALL show and select what was copied.

## Rationale

The design's toolbar starts with Import and the empty state of a folder says "Drop files here or Import"; the editor had neither, and files had to be copied with the system's file manager, followed by Refresh.

## Acceptance criteria

1. Import opens a file dialog in which several files can be chosen; cancelling it copies nothing.
2. Each file is copied into the folder shown, and each folder with everything in it. The originals are not changed.
3. A `.gltf` file that names files beside it in its `buffers` or `images` is copied with them into a new folder named after the model, keeping their relative paths.
4. A name that is taken in the folder gets the first free number: `crate 2.png`, then `crate 3.png`.
5. A folder is not copied into itself or into a folder inside it; such a source, and any source that cannot be copied, is reported in the Console, and the other sources are still copied.
6. After a copy, the pane reads the folder again, the first file copied is the selected asset, the asset registry knows the new files, and the Console says how many items were imported and where.
7. Files dropped on the window while a project is open are imported as with Import. While files are dragged over the window, the grid shows a frame of the accent and where they will go.

## Verification

`req_editor_133_*` in `crates/vibe-editor/tests/assets/import.rs` answer the dialog with prepared files and drop files with egui's events of dropped files; `req_editor_133_*` in `crates/vibe-editor/src/session/import/tests.rs` and `crates/vibe-editor/src/session/import/stage.rs` check the free names and the refusal of a folder copied into itself. The look of criterion 7 is judged by eye.

## Notes

Import copied on the interface thread (ADR-0050, Consequences). It copies in the background as a task since REQ-EDITOR-190 (ADR-0073); the tests of the shell run frames until it is done.
