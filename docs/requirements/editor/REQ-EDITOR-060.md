# REQ-EDITOR-060: The scene files of the editor end in .scene.json

| Field | Value |
|---|---|
| ID | REQ-EDITOR-060 |
| Area | Editor |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #46; `AssetKind::of_file` in `crates/vibe-editor/src/shell/assets/scan.rs`; `NativeFilePicker` in `crates/vibe-editor/src/window/file_picker.rs` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL treat a file as a scene when its name ends in `.scene.json`, upper and lower case alike, and SHALL save a new scene under a name with that ending.

## Rationale

The editor has three answers to "which files are scenes":

- Save Scene As suggests `<scene name>.scene.json` (`save_request` in `crates/vibe-editor/src/shell/dialogs/files.rs`), and `OpenScene` removes `.json` and `.scene` from a file name to get the scene's name.
- The file dialogs filter on `.json` (`NativeFilePicker`).
- The Assets pane counts every `.json` and every `.vibe` file as a scene (`AssetKind::of_file`). A double click on a JSON file that is not a scene tries to open it and puts an error in the Console. `docs/editor/scene-management.md` and `docs/editor/asset-browser.md` list this as a known limitation.

Nothing in the repository writes or reads a scene with the extension `.vibe`; only `AssetKind::of_file` names it.

The engine does not care about the name of a scene file (`docs/architecture/scene-format.md`), and its example is `main.scene.json`. One ending, the one the editor already suggests, tells scenes apart from other JSON files of a project.

## Acceptance criteria

1. In the Assets pane, `level.scene.json` and `LEVEL.SCENE.JSON` are of the kind Scene. `data.json`, `level.vibe` and `scene.json.bak` are of the kind Other.
2. The Scenes filter of the pane lists only files of the kind Scene, and only those can be dragged to the viewport to be opened or opened with a double click.
3. Save Scene As suggests `<scene name>.scene.json`.
4. When the name chosen in Save Scene As does not end in `.scene.json`, the scene is written under a name that does: a name ending in `.json` gets `.scene` before it (`level.json` becomes `level.scene.json`), and any other name gets `.scene.json` after it (`level` becomes `level.scene.json`). The Console says which file was written.
5. Open Scene... opens a scene file with any name, for example `old_level.json`, through the All Files filter. Save Scene then writes to that same file and does not rename it.
6. The name of the scene shown on the tab for `level.scene.json` is "level", as before.

## Verification

To be written: tests named `req_editor_060_*`. Criteria 1 and 2 without an interface in `crates/vibe-editor/src/shell/assets/tests.rs` and with `egui_kittest` in `crates/vibe-editor/tests/assets.rs`. Criteria 3 to 5 in `crates/vibe-editor/tests/save_dialogs.rs`, with the picker that answers with prepared paths.

## Notes

This changes what three `Verified` requirements state: REQ-EDITOR-017, criterion 2 (Scenes: `.json`, `.vibe`), REQ-EDITOR-030, criterion 4 (a scene is `.json`, `.vibe`), and the Notes of REQ-EDITOR-018 (every `.json` file counts as a scene). The pull request that implements this requirement updates those files and the two pages named above.

The Scene Files filter of the native file dialogs is not part of the criteria. A native dialog filters on the last extension of a name, and whether a filter for `scene.json` works on every platform was not checked. The filter may stay `.json`.

The engine keeps loading a scene from any path. This requirement is about the editor only.

Alternatives considered:

- `.json` for every scene, and a look into the file to tell a scene from other JSON. Every JSON file of the content folder would have to be read when the pane is filled.
- An extension of its own, such as `.vscene` or `.vibe`. Text editors and other tools would no longer treat the file as JSON, and the example scene and every document would have to change.
- Renaming the file in criterion 5. Rejected: a save should not move a file that the user opened by name.

`assets/scenes/test_scene.json` did not have the ending. It is `assets/scenes/test.scene.json` since REQ-SCENE-015.
