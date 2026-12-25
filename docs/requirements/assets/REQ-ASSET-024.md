# REQ-ASSET-024: A game writes the packs of its project with its own component types

| Field | Value |
|---|---|
| ID | REQ-ASSET-024 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #623; `docs/decisions/ADR-0034-a-build-of-the-project.md`; G9 of `devlog/roadmap/demo-game.md`; issue #1298 for criterion 7 |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

A game made with `Game` and started on a project SHALL write a pack of the runtime scenes of every scene of the project's content folders, built with the game's component types, and a pack of every asset that these scenes name and of every asset that the game names for the build, into a folder that it is given, so that a build of the project holds what the game needs.

## Rationale

The engine could build a pack of scenes (REQ-SCENE-026) and a pack of assets (REQ-ASSET-012), but nothing built them for a project, and the editor cannot build the scenes of a game: it does not link the game's component types (ADR-0028), and a pack built with other types is refused (REQ-SCENE-029). The program of the game writes the packs, as it writes its component types for the editor (ADR-0034).

## Acceptance criteria

1. `Project::scenes` lists every file ending in `.vscene` in the content folders of the project and the folders under them, by its path against the folder of the project with `/` between the parts, sorted; files and folders whose names begin with a dot, such as the editor's autosaved copies, and files outside the content folders are not listed.
2. `Game::build_packs(folder)` writes `Scenes.vpack`, `Scenes.vidx`, `Assets.vpack` and `Assets.vidx` into the folder, which it makes. The pack of scenes has each scene of criterion 1 under that name, built with the component types of the game, also those that the game registered.
3. The pack of assets has every asset that these scenes name (REQ-ASSET-012, criterion 2), under its path against the folder of the project, readable through `AssetReader::of_pack_files` with any asset root.
4. A scene that names an asset that cannot be read fails the build, with an error that names the asset; a game that was not started on a project fails with `BuildPacksError::NoProject`.
5. Nothing is written, and the build fails, when the content folders have no scene, when the project names no start scene, or when the start scene is not among the scenes of criterion 1.
6. `Game::run` with the environment variable `VIBE_BUILD_PACKS` (`vibe_engine::BUILD_PACKS`) naming a folder writes the packs there and returns without a window; when they cannot be built it writes a line that begins with `error:` on the error output and ends the process with the exit code 1. A game on a build (REQ-ASSET-025) leaves the variable alone: it writes a warning and runs as without it.
7. `Game::assets_named_by_code(names)` names assets that the build does not find in the scenes: those that only the code of the game names, and those that a component type of the game names. Each name is the path of the file against the folder of the project. `Game::build_packs` writes each of them into the pack of assets, beside those of criterion 3: a model with every picture file that it shows, and a sheet with its picture (REQ-ASSET-012, criterion 2). A name whose file cannot be read fails the build, with an error that names the asset and says that the code of the game names it; for a picture of a model or of a sheet, the error names the model or the sheet too. Without the call the pack of assets is that of criterion 3.

## Verification

`req_asset_024_the_scenes_of_a_project_are_those_of_its_content_folders` in `crates/vibe-assets/src/project/packs.rs` checks criterion 1. `req_asset_024_the_packs_hold_the_scenes_and_their_assets` and `req_asset_024_a_missing_asset_fails_the_build` in `crates/vibe-engine/tests/project_packs.rs` check criteria 2 to 4, and `req_asset_024_the_start_scene_has_to_be_in_the_pack` criterion 5, with `Game::into_app`, without a window. Criterion 6 is checked by the editor's tests of a build (`crates/vibe-editor/tests/build_game.rs`, REQ-EDITOR-082), whose program writes the packs through `Game::run` and fails with the exit code, and by `req_asset_024_a_build_does_not_build_again` in `crates/vibe-engine/src/game/build_packs.rs` for a game on a build. `req_asset_024_the_assets_that_only_the_code_names_are_packed` and `req_asset_024_a_name_of_the_code_that_is_not_there_fails_the_build` in `crates/vibe-engine/tests/project_packs.rs` check criterion 7; the error for a picture of a model of the list is checked by `req_asset_012_a_missing_asset_of_the_list_says_that_the_code_names_it` in `crates/vibe-engine/tests/scene_assets.rs`, in the build step that both use.

## Notes

The runtime scenes are kept in `.vibe/Built/Scenes` of the project, so that the next build builds again only what changed (REQ-SCENE-030). Worlds are not built in parts here (ADR-0034, "Not decided here").

### As built (issue #1298): the assets that only the code names

Criterion 7. Before it, `Game::build_packs` gave the build step of REQ-ASSET-012 an empty list for these assets, so a model that only the code of a game loads was missing from the build, and the build said nothing.

The game names them in its setup, and not in the project file (ADR-0034, amendment of 2026-12-25). An asset that the code names and that the game did not give to `Game::assets_named_by_code` is still not in the pack: the build cannot find such a name, because the code can make it while it runs. The game of the build then fails to load it, and says so in its log.
