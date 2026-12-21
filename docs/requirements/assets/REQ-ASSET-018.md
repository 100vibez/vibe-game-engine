# REQ-ASSET-018: The build step writes a model into the pack in the form of the engine

| Field | Value |
|---|---|
| ID | REQ-ASSET-018 |
| Area | Assets |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #468; decision 3 of `docs/decisions/ADR-0017-file-formats.md`; `devlog/research/study-file-formats.md` |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

The build step SHALL read each model from its source file and write it into the pack in a form of the engine, and a game that is given a pack SHALL load a model from that form without reading the source format.

## Rationale

A pack carries the glTF file of a model as it is (REQ-ASSET-012), and the game parses it at load: JSON, buffers, and the search for the pictures. A picture is processed once and kept in a form for the GPU; a model is not. A reader of another source format, such as FBX, is large and partly in C, and does not belong in a game or in a browser. With one form of the engine in the pack, the game reads one thing, and a new source format costs a reader in the build step only.

## Acceptance criteria

1. For each model that the build step takes (REQ-ASSET-012), the pack has the model in the form of the engine, and the game finds it by the same name as the source file.
2. A game that is given a pack loads the model without calling the reader of the source format.
3. The model that is loaded from the pack is the model that is read from the source file: a test loads both and compares them.
4. The data that a model keeps in files of its own (buffers) is inside the form. A picture that a model names stays an asset of its own, so that a picture that two models show is in the pack once.
5. The same input gives the same bytes.
6. The form names its version. A game refuses a model of another version with an error that says to build the pack again.
7. A game without a pack reads the source file, as today.
8. What the source file has and the form does not carry is returned by the build step as values, with the name of the model.

## Verification

Tests named `req_asset_018_*`, with a temporary asset root and pack: a model with a buffer file and a picture is built and loaded; the comparison of criterion 3; a reader that counts its calls for criterion 2; two builds compared byte for byte; a model of another version.

## Notes

It needs the type of REQ-ASSET-017.

The form is left to the design. The encoding of runtime scenes (REQ-SCENE-027) is a candidate, and vertex data is large, so it is measured first.

A reader of another source format is its own requirement, when it is wanted (line 6 of ADR-0017). It runs in the build step and in the editor, never in a game.

The form of a picture in the pack is a separate question (the note of REQ-ASSET-012).
