# REQ-ASSET-024: A game writes the packs of its project with its own component types

| Field | Value |
|---|---|
| ID | REQ-ASSET-024 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #623; `docs/decisions/ADR-0034-a-build-of-the-project.md`; G9 of `devlog/roadmap/demo-game.md` |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

A game made with `Game` and started on a project SHALL write a pack of the runtime scenes of every scene of the project's content folders, built with the game's component types, and a pack of every asset that these scenes name, into a folder that it is given, so that a build of the project holds what the game needs.

## Rationale

The engine could build a pack of scenes (REQ-SCENE-026) and a pack of assets (REQ-ASSET-012), but nothing built them for a project, and the editor cannot build the scenes of a game: it does not link the game's component types (ADR-0028), and a pack built with other types is refused (REQ-SCENE-029). The program of the game writes the packs, as it writes its component types for the editor (ADR-0034).

## Acceptance criteria

1. `Project::scenes` lists every file ending in `.vscene` in the content folders of the project and the folders under them, by its path against the folder of the project with `/` between the parts, sorted; files and folders whose names begin with a dot, such as the editor's autosaved copies, and files outside the content folders are not listed.
2. `Game::build_packs(folder)` writes `Scenes.vpack`, `Scenes.vidx`, `Assets.vpack` and `Assets.vidx` into the folder, which it makes. The pack of scenes has each scene of criterion 1 under that name, built with the component types of the game, also those that the game registered.
3. The pack of assets has every asset that these scenes name (REQ-ASSET-012, criterion 2), under its path against the folder of the project, readable through `AssetReader::of_pack_files` with any asset root.
4. A scene that names an asset that cannot be read fails the build, with an error that names the asset; a game that was not started on a project fails with `BuildPacksError::NoProject`.
5. Nothing is written, and the build fails, when the content folders have no scene, when the project names no start scene, or when the start scene is not among the scenes of criterion 1.
6. `Game::run` with the environment variable `VIBE_BUILD_PACKS` (`vibe_engine::BUILD_PACKS`) naming a folder writes the packs there and returns without a window; when they cannot be built it writes a line that begins with `error:` on the error output and ends the process with the exit code 1. A game on a build (REQ-ASSET-025) leaves the variable alone: it writes a warning and runs as without it.

## Verification

`req_asset_024_the_scenes_of_a_project_are_those_of_its_content_folders` in `crates/vibe-assets/src/project/packs.rs` checks criterion 1. `req_asset_024_the_packs_hold_the_scenes_and_their_assets` and `req_asset_024_a_missing_asset_fails_the_build` in `crates/vibe-engine/tests/project_packs.rs` check criteria 2 to 4, and `req_asset_024_the_start_scene_has_to_be_in_the_pack` criterion 5, with `Game::into_app`, without a window. Criterion 6 is checked by the editor's tests of a build (`crates/vibe-editor/tests/build_game.rs`, REQ-EDITOR-082), whose program writes the packs through `Game::run` and fails with the exit code, and by `req_asset_024_a_build_does_not_build_again` in `crates/vibe-engine/src/game/build_packs.rs` for a game on a build.

## Notes

The runtime scenes are kept in `.vibe/Built/Scenes` of the project, so that the next build builds again only what changed (REQ-SCENE-030). Worlds are not built in parts here (ADR-0034, "Not decided here").
