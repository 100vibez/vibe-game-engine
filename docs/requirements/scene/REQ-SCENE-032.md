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
