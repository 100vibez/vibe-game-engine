# REQ-ASSET-001: A path of an asset is read against the asset root

| Field | Value |
|---|---|
| ID | REQ-ASSET-001 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #346; decision 3 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

The engine SHALL read the path of an asset against the asset root, a folder that the game names when it starts.

## Rationale

The engine gives the text of `Mesh`, `Material` and `Skybox` to the file system as it is, so a path is read against the working directory of the process. The editor writes paths against the project folder (REQ-SCENE-011). The two agree only when the game is started from the project folder.

## Acceptance criteria

1. A game can name the asset root before its first frame.
2. With the root `R`, the asset `models/hero.glb` is read from the file `R/models/hero.glb`, whatever the working directory is.
3. When the game names no root, the root is the working directory.
4. The model of a `Mesh`, each texture of a `Material` and the picture of a `Skybox` are read against the same root.
5. A path that is absolute is read as it is.
6. A file that a model file names is read against the folder of the model file, as today.

## Verification

Tests named `req_asset_001_*`:

- `crates/vibe-assets/tests/asset_names.rs`, on `AssetRoot::file_of`: criteria 2, 3 and 5. The test of criterion 2 writes a file in a temporary folder and reads it through the root, from another working directory.
- `crates/vibe-engine/src/render/asset_paths.rs`, on the copies of `Mesh`, `Material` and `Skybox` that the renderer gets from a world: criteria 1, 3 and 4.

Criterion 6 is an inspection: the code that reads a model file did not change, and it gets the path of the file under the root.

## Notes

Criterion 5 keeps games working that name a file outside their project. A built game that loads from a pack cannot have such a path; the line of work for packs decides what happens to it then.

A path that leaves the root, such as `../shared/a.png`, is not refused here, for the same reason.

The root is set once. Changing it while assets are loaded is not asked for.

A tool that opens a project sets the root to the folder of the project. That is a requirement of the tool, not of this one.

**As built (issue #354).** The root is the resource `AssetRoot` of `vibe-assets`. A game adds it with `Game::resource` or `App::insert_resource`. The renderer copies the components of a world when they change; the copy holds the file under the root, and the component keeps the text that the game wrote. So the root is read when a component is added or changed, and a root that is set later does not reach the entities that exist.

Not tried: a window with a model under a root. The repository has no model file. The tests stop at the text that the loaders are given.
