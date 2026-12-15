# REQ-SCENE-032: A scene file has the ending `.vscene`

| Field | Value |
|---|---|
| ID | REQ-SCENE-032 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #468; decision 2 of `docs/decisions/ADR-0017-file-formats.md`; `devlog/research/study-file-formats.md` |
| Crates | `vibe-scene`, `vibe-assets`, `vibe-editor`, `vibe-engine` |

## Requirement

The engine and the editor SHALL keep a scene in a file that ends in `.vscene`, and no code SHALL treat `.scene.json` as the ending of a scene file.

## Rationale

A scene file ends in `.scene.json` today. Every tool takes it for general JSON: a formatter of a repository can change its order and its indentation, and then the file no longer has the bytes that the engine writes (REQ-SCENE-017). `AssetType::from_extension` takes the text after the last dot, which is `json`, and does not know that the file is a scene. The editor has its own code for the two dots, in `crates/vibe-editor/src/scene/file_name.rs` and in two places of `open_scene.rs`. The same function knows the endings `scene`, `scn`, `mat`, `material` and `rhai`, which nothing writes.

## Acceptance criteria

1. The editor saves a scene as `<name>.vscene`. Its autosave file is `.<name>.vscene.autosave`.
2. The editor lists and opens the files that end in `.vscene`, and shows the name of a scene without its ending. A file that ends in `.scene.json` is not listed as a scene.
3. The type of a file from its ending is a scene for `.vscene`, and for no other ending.
4. The function that gives the type of a file from its ending names no ending that nothing in the engine or the editor reads or writes.
5. No code handles the ending `.scene.json`. The code of the editor for an ending with two dots is removed.
6. The content of a scene file does not change: a file that is renamed from `.scene.json` to `.vscene` is read as it is.
7. The scene files of this repository, the examples and the documentation use `.vscene`.

## Verification

Tests named `req_scene_032_*`: the type of a file from its ending; a scene file of before, renamed, is read. Tests of the editor for the list of scenes, the name that is shown and the autosave file. A search of the repository for `.scene.json` finds no code and no file.

## Notes

The syntax stays JSON (decision 1 of ADR-0017).

The old ending is not read after this change, by the decision of the maintainer in pull request #469: nothing is kept for files of before while the engine is in heavy development.

A game gives the engine the path of its scene, and the engine reads the file of that path. It does not look at the ending.

The documentation says how a text editor is told to colour a `.vscene` file as JSON.

### As built (issue #470)

All seven criteria.

**The editor.** `crates/vibe-editor/src/scene/file_name.rs` is the one place that knows the ending: `SCENE_FILE_ENDING`, `is_scene_file`, `scene_file_path` and the new `scene_name`, which gives the name of a scene from the name of its file. The two places of `open_scene.rs` that cut `.json`, `.scene` and `.vibe` off a name now ask `scene_name`. The filter of the native file dialogs is `vscene`; it was `json`.

**A name that is chosen in Save Scene As** and does not end in `.vscene` gets the ending after it. The rule of before for a name that ends in `.json` is gone: `level.json` is written as `level.json.vscene`. REQ-EDITOR-060 was changed to say so, and has a note about it.

**The type of a file from its ending.** `AssetType::from_extension` gives a scene for `vscene`. The endings `scene`, `scn`, `mat`, `material` and `rhai` are removed. The endings of sound files stay, though the engine plays no sound: the scan of the editor gives such a file its metadata. The variants `AssetType::Material` and `AssetType::Script` stay in the type; no ending gives them now.

**A consequence:** the scan of the editor now sees a scene file as an asset, and writes a `.vmeta` beside it, as it does for a model or a picture. Before, a scene had the ending `json`, which the scan passed over.

**Renamed:** `assets/scenes/test.vscene`, `examples/game-from-scene/assets/main.vscene`, and every name of a scene file in the code, the tests and the documentation. A search for `.scene.json` finds this requirement, ADR-0017, the study, the archive of the devlog, the history in REQ-EDITOR-060, and four lines of tests that say that the old ending is not a scene.

**For a text editor:** `docs/scenes/scene-format.md` says how `.vscene` is shown as JSON, and `.gitattributes` has the line for the web view.

Tests: `req_scene_032_*` in `crates/vibe-editor/src/scene/file_name.rs` and in `crates/vibe-assets/src/path.rs`; the tests `req_editor_060_*` and `req_editor_046_*` of the editor, with the new ending; `req_scene_015_*` in `crates/vibe-engine/tests/repository_scenes.rs`, which reads the two renamed files of the repository.

