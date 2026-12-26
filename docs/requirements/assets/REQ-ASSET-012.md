# REQ-ASSET-012: A build step writes the assets of a game into a pack

| Field | Value |
|---|---|
| ID | REQ-ASSET-012 |
| Area | Assets |
| Priority | Medium |
| Status | Verified |
| Source | Issue #447; line 7 of `docs/decisions/ADR-0013-assets.md`; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md`; issues #1298 and #1366 for the list of more names; issue #1370 for a file of two names |
| Crates | `vibe-assets` |

## Requirement

The engine SHALL have a build step that writes the asset files that a game names into an asset pack.

## Rationale

A game reads each model and picture as its own file under the asset root. A shipped game then carries a folder of many files, and a game on the web cannot read a folder at all. `vibe-assets` has a pack format with chunks, compression, an index and a packer, and nothing at run time or in a build uses them. The build step of scenes (REQ-SCENE-026) writes a pack, and the assets that those scenes name belong beside them.

The rationale describes the code before issue #449.

## Acceptance criteria

1. A function of the engine takes the asset root, the names of assets and a place to write, and writes one pack with the bytes of each file. A model is written in the form of the engine, made from its file and its buffers (REQ-ASSET-018).
2. The names can be given as a list, and as the scenes of REQ-SCENE-026: then every asset that a component of those scenes names is taken, and every picture file that such a model shows. The buffers of a model are inside its form in the pack (REQ-ASSET-018). With the scenes, a list of more names can be given, for the assets that only the code of the game names: a model or a sheet of that list is taken with the picture files that it shows, as one that a scene names. A name of that list is the path of a file against the asset root, in any spelling that stays under the root.
3. An asset is found in the pack by its name in the one spelling of REQ-ASSET-002.
4. A name whose file is missing stops the build with an error that names the asset and, when it came from a scene, the scene and the entity. When it came from the list of more names of criterion 2, the error says that the code of the game names it, and names the model or the sheet of the list that shows it. A name of that list that is absolute, that begins with a drive of Windows or that leaves the asset root, also when its file is under the root, or that is a scene, stops the build with an error that gives the name. After any of these errors nothing is written.
5. The same input gives the same bytes.
6. A second build with nothing changed writes nothing. An asset is written again when the content of its file changed, by the rules of REQ-SCENE-030, and the pack has the bytes of a build from nothing.
7. The build step does not change a file under the asset root.

## Verification

Tests named `req_asset_012_*` in `vibe-assets`, with a temporary asset root: a list of names; the assets of a scene, with a model that names a picture; a missing file; two builds compared byte for byte; one file changed between two builds.

## Notes

Whether scenes and assets are in one pack or in two is left to the design.

**To decide: the form of a picture in the pack.** This requirement carries the bytes of the file, so the game still decodes and compresses each picture when it loads. The renderer keeps compressed textures in a folder between runs; a pack could carry that form, for one stated GPU format. That is a larger piece and would be its own requirement.

Which component fields name an asset is known to the engine for its own types (decision 1 of ADR-0013). A type of a game that names an asset is not seen by criterion 2. `Game::build_packs` finds the fields that the game declares as assets (REQ-ASSET-024, criterion 9); the game adds other names to the list.

### As built (issue #449)

This is the first part: criteria 1, 3, 4, 5 and 7, for a list of names. The assets that scenes name came with issue #457, below. **Open, so the status is `Implemented`:** building only what changed (criterion 6).

The functions are `build_asset_pack(root, reader, names, pack, index)`, which writes to any two writers, and `build_asset_pack_files(root, reader, names, pack, index)`, which writes two files. They are in `vibe-assets`. Each name is read against the root through the `AssetReader`, as a game reads it. They return an `AssetPackReport`: the names that were written, the bytes of the files, and the id of the build.

**One pack is two files**, as the pack code of `vibe-assets` has it: the pack with the chunks (`.vpack`) and its index (`.vidx`).

**By name** (criterion 3). The index of a pack is by GUID. The GUID of an asset is `guid_of_name(name)`: the UUID of version 5 of the name in its one spelling, in a fixed namespace. So no table of names is stored, and two spellings of one path find one asset. The pack does not hold the names themselves.

**The same bytes** (criterion 5). The assets are written in the order of their names, each name once in the index and each content once in the pack, at the place of its first name (since issue #1370). The id of the build is made from the GUID, the size and a hash of the content of each asset, so it is the same for the same input and changes with one byte of one file. The content of a model is its form (REQ-ASSET-018), made from the model file and its buffers: one byte of a buffer file changes it, and one that the form does not carry does not. Chunks are compressed with zstd at its default level.

**Errors** (criterion 4). Every file is read once before anything is written. A file that cannot be read is `AssetPackError::Asset`, with the name and the file. The file of each content is read a second time when it is written, by its first name; one that changed in between is `AssetPackError::Changed`. The files are written under other names and put in their places at the end, so a failed build leaves an earlier pack as it was.

One asset of a pack is smaller than 4 GiB, by the format of the pack.

Tests: `crates/vibe-assets/tests/pack_build.rs`.

### As built (issue #457)

Criterion 2, and the scene and the entity in the error of criterion 4. Criterion 6 is still open.

`assets_of_scenes(scenes, sources, root, reader)` of `vibe-engine` gives a `SceneAssets`: the names of the assets, each once and in its one spelling, each with the first entity that names it. `SceneAssets::build_pack_files(root, reader, more, pack, index)` writes them into a pack, together with a list `more` for the assets that only the code of the game names. The functions are in `vibe-engine` because it is the crate that knows which components name assets.

**Which scenes.** The text scenes, read from the sources of scenes (REQ-SCENE-018), with the entities of their instances put in and the changes applied (REQ-SCENE-020). So this part did not wait for the build step of REQ-SCENE-026. Only the entities that the spawner spawns count: an entity that is not enabled names no asset here.

**Which assets.** The model of a `Mesh`, the five pictures of a `Material` and the picture of a `Skybox`: the fields from which the engine derives its handle components (REQ-ASSET-003). The list of the pictures of a material is one function that both use.

**The files of a model.** Each model is read once. The pictures are those that one of its materials shows, which are the ones that the engine loads with the model. Until REQ-ASSET-018 (issue #1226) the buffers that a model keeps in files of their own were listed too; the build step now writes them into the form of the model.

**Errors.** A scene that cannot be read or is not valid is `SceneAssetsError::Scene`. A model that cannot be read is found while the assets are listed; a picture is found when the pack is built. Both are `SceneAssetsError::Asset`, with the asset, the scene that was given to the build step, and the id and the name of the entity. For an entity of an instance the id is the derived one.

**Not found**, as the notes above say: an asset that a component type of a game names. Data of a `Mesh`, a `Material` or a `Skybox` that its type cannot read is passed over without an error; the spawner gives its warning for it when the scene is spawned.

`SceneDocument::spawned_entities` of `vibe-scene` is new: the entities that the spawner spawns.

Tests: `crates/vibe-engine/tests/scene_assets.rs`.

### As built (issue #1298): the list of the game

The second sentences of criteria 2 and 4. The list `more` of `SceneAssets::build_pack_files` was written into the pack name by name: a model that only the code of a game names came without its pictures, and a name of the list that was missing gave the error of the pack, which does not say where the name comes from. `Game::build_packs` gave the list empty (REQ-ASSET-024, criterion 7).

**What the list brings.** Each name of the list is read in its one spelling. A model, told by the ending of its name as the build step of criterion 1 tells it, is read once, and the picture files that its materials show are taken, as for a model of a scene. A sheet, a name that ends in `.vsheet`, is read once and its picture is taken. Every other name is taken as it is.

**Errors.** A file of the list that cannot be read is `SceneAssetsError::Named` (since issue #1366 `Listed`, below), with the asset and the name of the list that brings it: itself, or the model or the sheet that shows it. A model or a sheet of the list that cannot be read is found before anything is written; a picture or another file when the pack is built, and then nothing is written either. A name that a scene names too keeps the error with the scene and the entity.

Tests: `req_asset_012_a_model_and_a_sheet_of_the_list_come_with_their_pictures` and `req_asset_012_a_missing_asset_of_the_list_says_that_the_code_names_it` in `crates/vibe-engine/tests/list_of_the_game.rs`.

### As built (issue #1366): the names of the list are checked

The last sentences of criteria 2 and 4. A review of the list found names that were packed and that a game could not find, and sentences of the criteria without a test.

**A name against the root.** A name of the list was taken as its text. An absolute name, or one that leaves the root and comes back, was packed under that text. Code of the game that asks for the asset by the path of its file against the root then did not find it, though it was in the pack, and the file was there twice when a scene named it too. Such a name is now `SceneAssetsError::OutsideTheRoot`, with the name as it was given and the folder of the root. It is refused also when its file is under the root, because the build cannot tell which of the names the code asks with. Only the text of the name is looked at, never the file system: `a/../b.png` is the name `b.png`, and a link under the root that points out of it is taken, packed under its name under the root. Why the list refuses what a scene may name is in ADR-0034, amendment of 2026-12-25.

**A scene.** A name of the list that ends in `.vscene` is `SceneAssetsError::ListedScene`. A game reads scenes from a pack of scenes (REQ-SCENE-026); in a pack of assets a scene was bytes that nothing reads, and the assets that it names were not followed.

**The kind of a name** is told by its ending only: a model as the build step of criterion 1 tells it, a sheet by `.vsheet`, a scene by `.vscene`. Every other name is the bytes of its file, and what such a file names is not followed.

**Errors.** `SceneAssetsError::Named { name, of, error }` is now `SceneAssetsError::Listed { name, from, error }`, beside `Asset { name, from, error }`. The list is read and checked before any file is read for the pack. A name of the build is of a scene or of the list, and the error says which: a name that both have keeps the error with the scene and the entity.

Tests, in `crates/vibe-engine/tests/list_of_the_game.rs`: the two above, of which the second now has a sheet that is missing, a sheet that is not valid and a sheet whose picture is missing; `req_asset_012_settings_of_the_list_that_are_not_valid_say_that_the_code_names_them`; `req_asset_012_a_name_of_the_list_is_a_path_against_the_root`; `req_asset_012_a_name_of_the_list_that_is_not_a_path_under_the_root_is_refused`; `req_asset_012_a_scene_in_the_list_is_refused`. `req_asset_012_a_name_of_a_scene_and_of_the_list_keeps_the_error_of_the_scene` is in `crates/vibe-engine/tests/scene_assets.rs`.

### As built (issue #1370): the same content is written once

Two scenes can name one file in two ways that are not two spellings of one name: by its path against the root, and by its absolute path or a path that leaves the root. Each is a name of its own (criterion 3), and the bytes of the file were in the pack for each of them. Now each name has its entry in the index, and content of the same size and hash is written once: the entries have the same place in the pack. This holds for any two assets with the same content, and for a model by its form. `AssetPackReport::bytes` counts such content once. `PACK_BUILD_VERSION` was 3 with this change. What was weighed is in ADR-0034, amendment of 2026-12-26.

The list of the game refuses a name that begins with a drive of Windows (criterion 4), by its text and on every system: `C:coin.gltf` is not absolute, and Windows reads it from outside the root. Tests: `req_asset_012_a_name_of_the_list_that_is_not_a_path_under_the_root_is_refused` and `req_asset_012_a_name_of_the_list_with_a_colon_is_no_drive` in `crates/vibe-engine/tests/list_of_the_game.rs`.

Tests: `crates/vibe-assets/tests/pack_shared_content.rs`, and `crates/vibe-engine/tests/one_file_two_names.rs` with the build of a project and a game on it.

### As built (issue #537): only what changed

Criterion 6 is built, so every criterion is met and the status is `Verified`. The rules are those of REQ-SCENE-030: the content counts and not the time of a file, and the result is the one of a build from nothing.

**What is kept is the pack itself.** There is no other folder. `build_asset_pack_files` reads every file once and makes the id of the build, as before. Then it opens the pack and the index that are at the two files.

**Nothing changed.** When that pack has the id of the build, and for every asset the bytes of its content, nothing is written: the two files keep their bytes and their times. `AssetPackReport::written` is `false`. The check reads the whole pack, expands each asset and hashes it, so a pack that is damaged is not taken for the pack of the build.

**Something changed.** The pack is written again, under another name and then put in its place, as before. An asset whose content is the same as in the old pack is taken from it: its compressed bytes are copied, and its file is not read a second time and not compressed. `AssetPackReport::kept` has the names of these assets. The copied bytes are expanded and hashed first, so damaged bytes of the old pack are not taken into the new one; such an asset is read and compressed again.

**The bytes of a build from nothing.** The same content compresses to the same bytes, so a pack with copied bytes is the pack of a build from nothing. Tests compare the two files with such a build after each change of a list of changes, and with every byte of the old pack damaged in turn.

**The version of the build step** is a number in the code, `PACK_BUILD_VERSION`, and is part of the id of a build. It is raised when the build step gives other bytes for the same files, for example with another compression. A pack of an older build step is then written again whole. Version 2 writes each model in the form of the engine (REQ-ASSET-018, issue #1226). So the id of a build is another number than before this issue, for the same files.

**`build_asset_pack`**, which writes to two writers, has no earlier pack: it writes everything, as before.

**A pack of scenes** (REQ-SCENE-026) is written by the same function, so it gets the same: a build of scenes that gives the same runtime scenes writes nothing.

**Limits.**

- A byte of the old pack that nothing reads, such as a byte between two chunks, can be damaged and stay, when nothing changed. The pack is still read right.
- Every file is still read once in every build, for its hash. The time of a file is never used.

**Measured** (release build, 32 files of 1 MiB on the disk, 3 runs):

| Content | From nothing | Nothing changed | One file changed |
|---|---|---|---|
| Bytes of 64 values in no order (a pack of 25 MB) | 40 to 54 ms | 30 to 41 ms | 44 to 49 ms |
| Text with lines that are alike (a pack of 4 MB) | 64 to 65 ms | 22 ms | 25 ms |

So taking an asset from the old pack saves time for content that takes work to compress, and saves nothing for content that does not compress: checking the copied bytes costs as much as compressing them again. A picture or a model with compressed data is of the second kind. Copying without the check was not measured; it would take damaged bytes along.

Tests: `crates/vibe-assets/tests/pack_build_again.rs`, and `req_asset_012_a_pack_of_scenes_that_did_not_change_is_not_written` in `crates/vibe-engine/tests/scene_pack.rs`.
