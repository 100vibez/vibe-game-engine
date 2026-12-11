# REQ-ASSET-012: A build step writes the assets of a game into a pack

| Field | Value |
|---|---|
| ID | REQ-ASSET-012 |
| Area | Assets |
| Priority | Medium |
| Status | Accepted |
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

### As built (issue #449)

This is the first part: criteria 1, 3, 4, 5 and 7, for a list of names. **Open, so the status is `Accepted`:** the assets that scenes name (criterion 2, with the scene and the entity in the error of criterion 4), which waits for the build step of REQ-SCENE-026, and building only what changed (criterion 6).

The functions are `build_asset_pack(root, reader, names, pack, index)`, which writes to any two writers, and `build_asset_pack_files(root, reader, names, pack, index)`, which writes two files. They are in `vibe-assets`. Each name is read against the root through the `AssetReader`, as a game reads it. They return an `AssetPackReport`: the names that were written, the bytes of the files, and the id of the build.

**One pack is two files**, as the pack code of `vibe-assets` has it: the pack with the chunks (`.vpack`) and its index (`.vidx`).

**By name** (criterion 3). The index of a pack is by GUID. The GUID of an asset is `guid_of_name(name)`: the UUID of version 5 of the name in its one spelling, in a fixed namespace. So no table of names is stored, and two spellings of one path find one asset. The pack does not hold the names themselves.

**The same bytes** (criterion 5). The assets are written sorted by name, each name once. The id of the build is made from the GUID, the size and a hash of the content of each asset, so it is the same for the same input and changes with one byte of one file. Chunks are compressed with zstd at its default level.

**Errors** (criterion 4). Every file is read once before anything is written. A file that cannot be read is `AssetPackError::Asset`, with the name and the file. Each file is read a second time when it is written; one that changed in between is `AssetPackError::Changed`. The files are written under other names and put in their places at the end, so a failed build leaves an earlier pack as it was.

One asset of a pack is smaller than 4 GiB, by the format of the pack.

Tests: `crates/vibe-assets/tests/pack_build.rs`.
