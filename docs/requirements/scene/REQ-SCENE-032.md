# REQ-SCENE-032: A scene file has the ending `.vscene`

| Field | Value |
|---|---|
| ID | REQ-SCENE-032 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #468; decision 2 of `docs/decisions/ADR-0017-file-formats.md`; `devlog/research/study-file-formats.md` |
| Crates | `vibe-scene`, `vibe-assets`, `vibe-editor`, `vibe-engine` |

## Requirement

The engine and the editor SHALL write a scene in a file that ends in `.vscene`, and SHALL still read a scene file that ends in `.scene.json`.

## Rationale

A scene file ends in `.scene.json` today. Every tool takes it for general JSON: a formatter of a repository can change its order and its indentation, and then the file no longer has the bytes that the engine writes (REQ-SCENE-017). `AssetType::from_extension` takes the text after the last dot, which is `json`, and does not know that the file is a scene. The editor has its own code for the two dots, in `crates/vibe-editor/src/scene/file_name.rs` and in two places of `open_scene.rs`. The same function knows the endings `scene`, `scn`, `mat`, `material` and `rhai`, which nothing writes.

## Acceptance criteria

1. The editor saves a new scene as `<name>.vscene`. Its autosave file is `.<name>.vscene.autosave`.
2. The content of the file does not depend on the ending: the same scene gives the same bytes under both.
3. A path with either ending is read as a scene, by a game, by the editor, and as the source of an instance (REQ-SCENE-018).
4. The editor lists scene files of both endings and shows the name of a scene without its ending.
5. A scene that was opened from a file with the old ending is saved to that file. The editor does not rename a file by itself.
6. The type of a file from its ending is a scene for `.vscene` and for `.scene.json`.
7. The function that gives the type of a file from its ending names no ending that nothing in the engine or the editor reads or writes.
8. One place in the code knows the old ending, and the rest asks it.
9. The scene files of this repository, the examples and the documentation use `.vscene`.

## Verification

Tests named `req_scene_032_*`: a scene written under both endings, compared byte for byte; a game and an instance that read each ending; the type of a file from its ending. Tests of the editor for the list of scenes, the name that is shown, the autosave file and saving a scene with the old ending.

## Notes

The syntax stays JSON (decision 1 of ADR-0017).

When the old ending stops being read is not decided. Criterion 8 makes that one change.

The documentation says how a text editor is told to colour a `.vscene` file as JSON.
