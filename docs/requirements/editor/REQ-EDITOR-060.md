# REQ-EDITOR-060: The scene files of the editor end in .vscene

| Field | Value |
|---|---|
| ID | REQ-EDITOR-060 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #46; `AssetKind::of_file` in `crates/vibe-editor/src/shell/assets/scan.rs`; `NativeFilePicker` in `crates/vibe-editor/src/window/file_picker.rs` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL treat a file as a scene when its name ends in `.vscene`, upper and lower case alike, and SHALL save a new scene under a name with that ending.

## Rationale

The editor has three answers to "which files are scenes":

- Save Scene As suggests `<scene name>.scene.json` (`save_request` in `crates/vibe-editor/src/shell/dialogs/files.rs`), and `OpenScene` removes `.json` and `.scene` from a file name to get the scene's name.
- The file dialogs filter on `.json` (`NativeFilePicker`).
- The Assets pane counts every `.json` and every `.vibe` file as a scene (`AssetKind::of_file`). A double click on a JSON file that is not a scene tries to open it and puts an error in the Console. `docs/editor/scene-management.md` and `docs/editor/asset-browser.md` list this as a known limitation.

Nothing in the repository writes or reads a scene with the extension `.vibe`; only `AssetKind::of_file` names it.

The engine does not care about the name of a scene file (`docs/scenes/scene-format.md`), and its example is `main.scene.json`. One ending, the one the editor already suggests, tells scenes apart from other JSON files of a project.

## Acceptance criteria

1. In the Assets pane, `level.vscene` and `LEVEL.VSCENE` are of the kind Scene. `data.json`, `level.vibe`, `level.vscene.bak` and `level.scene.json` are of the kind Other.
2. The Scenes filter of the pane lists only files of the kind Scene, and only those can be dragged to the viewport to be opened or opened with a double click.
3. Save Scene As suggests `<scene name>.vscene`.
4. When the name chosen in Save Scene As does not end in `.vscene`, the scene is written under a name that does: the name gets `.vscene` after it (`level` becomes `level.vscene`). The Console says which file was written.
5. Open Scene... opens a scene file with any name, for example `old_level.json`, through the All Files filter. Save Scene then writes to that same file and does not rename it.
6. The name of the scene shown on the tab for `level.vscene` is "level", as before.

## Verification

Tests named `req_editor_060_*`. Criterion 1: unit tests in `crates/vibe-editor/src/scene/file_name.rs` and `crates/vibe-editor/src/shell/assets/tests.rs`. Criterion 2: `req_editor_060_a_json_file_that_is_no_scene_is_not_listed_or_opened_as_one` with `egui_kittest` in `crates/vibe-editor/tests/assets/main.rs`; that only a file of the kind Scene is opened by a drop on the viewport is covered by `req_editor_030_only_models_and_scenes_are_dropped`. Criteria 3 to 6: two tests in `crates/vibe-editor/tests/save_dialogs.rs`, with the picker that answers with prepared paths.

## Notes

The rule for the names is in `crates/vibe-editor/src/scene/file_name.rs`. The question about unsaved changes uses it too, when it asks for the file of an untitled scene.

This changes what three `Verified` requirements state: REQ-EDITOR-017, criterion 2 (Scenes: `.json`, `.vibe`), REQ-EDITOR-030, criterion 4 (a scene is `.json`, `.vibe`), and the Notes of REQ-EDITOR-018 (every `.json` file counts as a scene). The pull request that implements this requirement updates those files and the two pages named above.

The Scene Files filter of the native file dialogs is not part of the criteria. A native dialog filters on the last extension of a name. Since REQ-SCENE-032 that is `vscene`, and the filter names it.

The engine keeps loading a scene from any path. This requirement is about the editor only.

Alternatives considered:

- `.json` for every scene, and a look into the file to tell a scene from other JSON. Every JSON file of the content folder would have to be read when the pane is filled.
- An extension of its own, such as `.vscene` or `.vibe`. Text editors and other tools would no longer treat the file as JSON, and the example scene and every document would have to change.
- Renaming the file in criterion 5. Rejected: a save should not move a file that the user opened by name.

`assets/scenes/test_scene.json` did not have the ending. It is `assets/scenes/test.vscene` since REQ-SCENE-015.

### Changed by REQ-SCENE-032 (issue #470)

The ending was `.scene.json` when this requirement was written, and the Rationale above describes that time. ADR-0017 decided the ending `.vscene`, with nothing kept for the old one. The requirement, its criteria and its tests now name `.vscene`. Criterion 4 lost its rule for a name that ends in `.json`.
