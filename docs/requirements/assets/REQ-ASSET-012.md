# REQ-ASSET-012: A build step writes the assets of a game into a pack

| Field | Value |
|---|---|
| ID | REQ-ASSET-012 |
| Area | Assets |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #447; line 7 of `docs/decisions/ADR-0013-assets.md`; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-assets` |

## Requirement

The engine SHALL have a build step that writes the asset files that a game names into an asset pack.

## Rationale

A game reads each model and picture as its own file under the asset root. A shipped game then carries a folder of many files, and a game on the web cannot read a folder at all. `vibe-assets` has a pack format with chunks, compression, an index and a packer, and nothing at run time or in a build uses them. The build step of scenes (REQ-SCENE-026) writes a pack, and the assets that those scenes name belong beside them.

## Acceptance criteria

1. A function of the engine takes the asset root, the names of assets and a place to write, and writes one pack with the bytes of each file.
2. The names can be given as a list, and as the scenes of REQ-SCENE-026: then every asset that a component of those scenes names is taken, and every file that such a model names as a file of its own.
3. An asset is found in the pack by its name in the one spelling of REQ-ASSET-002.
4. A name whose file is missing stops the build with an error that names the asset and, when it came from a scene, the scene and the entity.
5. The same input gives the same bytes.
6. A second build with nothing changed writes nothing. An asset is written again when the content of its file changed, by the rules of REQ-SCENE-030, and the pack has the bytes of a build from nothing.
7. The build step does not change a file under the asset root.

## Verification

Tests named `req_asset_012_*` in `vibe-assets`, with a temporary asset root: a list of names; the assets of a scene, with a model that names a picture; a missing file; two builds compared byte for byte; one file changed between two builds.

## Notes

Whether scenes and assets are in one pack or in two is left to the design.

**To decide: the form of a picture in the pack.** This requirement carries the bytes of the file, so the game still decodes and compresses each picture when it loads. The renderer keeps compressed textures in a folder between runs; a pack could carry that form, for one stated GPU format. That is a larger piece and would be its own requirement.

Which component fields name an asset is known to the engine for its own types (decision 1 of ADR-0013). A type of a game that names an asset is not seen by criterion 2; the game adds such names to the list.
