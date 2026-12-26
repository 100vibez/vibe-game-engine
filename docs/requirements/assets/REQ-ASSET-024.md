# REQ-ASSET-024: A game writes the packs of its project with its own component types

| Field | Value |
|---|---|
| ID | REQ-ASSET-024 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #623; `docs/decisions/ADR-0034-a-build-of-the-project.md`; G9 of `devlog/roadmap/demo-game.md`; issues #1298 and #1366 for criterion 7 and the last sentence of criterion 4 |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

A game made with `Game` and started on a project SHALL write a pack of the runtime scenes of every scene of the project's content folders, built with the game's component types, and a pack of every asset that these scenes name and of every asset that the game names for the build, into a folder that it is given, so that a build of the project holds what the game needs.

## Rationale

The engine could build a pack of scenes (REQ-SCENE-026) and a pack of assets (REQ-ASSET-012), but nothing built them for a project, and the editor cannot build the scenes of a game: it does not link the game's component types (ADR-0028), and a pack built with other types is refused (REQ-SCENE-029). The program of the game writes the packs, as it writes its component types for the editor (ADR-0034).

## Acceptance criteria

1. `Project::scenes` lists every file ending in `.vscene` in the content folders of the project and the folders under them, by its path against the folder of the project with `/` between the parts, sorted; files and folders whose names begin with a dot, such as the editor's autosaved copies, and files outside the content folders are not listed.
2. `Game::build_packs(folder)` writes `Scenes.vpack`, `Scenes.vidx`, `Assets.vpack` and `Assets.vidx` into the folder, which it makes. The pack of scenes has each scene of criterion 1 under that name, built with the component types of the game, also those that the game registered.
3. The pack of assets has every asset that these scenes name (REQ-ASSET-012, criterion 2), under its path against the folder of the project, readable through `AssetReader::of_pack_files` with any asset root.
4. A scene that names an asset that cannot be read fails the build, with an error that names the asset; a game that was not started on a project fails with `BuildPacksError::NoProject`. A build that fails for a scene, for an asset of a scene or for a name of criterion 7 leaves the files of an earlier build in the folder as they were.
5. Nothing is written, and the build fails, when the content folders have no scene, when the project names no start scene, or when the start scene is not among the scenes of criterion 1.
6. `Game::run` with the environment variable `VIBE_BUILD_PACKS` (`vibe_engine::BUILD_PACKS`) naming a folder writes the packs there and returns without a window; when they cannot be built it writes a line that begins with `error:` on the error output and ends the process with the exit code 1. A game on a build (REQ-ASSET-025) leaves the variable alone: it writes a warning and runs as without it.
7. `Game::assets_named_by_code(names)` names assets that the build does not find in the scenes: those that only the code of the game names, and those in a field of a component of the game that is not declared as an asset. Each name is the path of the file against the folder of the project, and stays in it. `Game::build_packs` writes each of them into the pack of assets, beside those of criterion 3: a model with every picture file that it shows, and a sheet with its picture (REQ-ASSET-012, criterion 2). A game on the build loads them from the pack by those paths (REQ-ASSET-025). A name whose file cannot be read fails the build, with an error that names the asset and says that the code of the game names it; for a picture of a model or of a sheet, the error names the model or the sheet too. A name that is absolute or that leaves the folder of the project, also when its file is in the folder, and a name of a scene, fail the build with an error that gives the name. Without the call the pack of assets is that of criterion 3.
8. A scene that names an asset by an absolute path, or by one that begins with a drive of Windows, is built, with a warning that names the asset, the scene and an entity that names it, once for each such name of a scene: `ProjectPacksReport::asset_warnings`. `Game::run` writes each on the error output, in a line that begins with `warning:`, and the editor's Console shows it as a warning.
9. The pack of assets has every asset in a field that a component type of the game declares as an asset (`FieldKind::Asset`, given with `Game::describe_component`), by path or by identity: a model with every picture file that it shows, and a sheet with its picture. One that cannot be read fails the build as in criterion 4, with the scene and the entity. A scene in such a field is in the pack of scenes (criterion 2), and fails the build in the same way when it is not a scene of criterion 1.

## Verification

`req_asset_024_the_scenes_of_a_project_are_those_of_its_content_folders` in `crates/vibe-assets/src/project/packs.rs` checks criterion 1. `req_asset_024_the_packs_hold_the_scenes_and_their_assets` and `req_asset_024_a_missing_asset_fails_the_build` in `crates/vibe-engine/tests/project_packs.rs` check criteria 2 to 4, and `req_asset_024_the_start_scene_has_to_be_in_the_pack` criterion 5, with `Game::into_app`, without a window. Criterion 6 is checked by the editor's tests of a build (`crates/vibe-editor/tests/build_game.rs`, REQ-EDITOR-082), whose program writes the packs through `Game::run` and fails with the exit code, and by `req_asset_024_a_build_does_not_build_again` in `crates/vibe-engine/src/game/build_packs.rs` for a game on a build. `req_asset_024_the_assets_that_only_the_code_names_are_packed`, `req_asset_024_a_game_on_the_build_loads_an_asset_that_only_the_code_names`, `req_asset_024_a_name_of_the_code_that_is_not_there_fails_the_build` and `req_asset_024_a_name_of_the_code_that_a_build_cannot_take_fails_the_build` in `crates/vibe-engine/tests/project_packs.rs` check criterion 7; the error for a picture of a model or of a sheet of the list, and the spellings of a name, are checked by the tests of the list in `crates/vibe-engine/tests/list_of_the_game.rs`, in the build step that both use. `req_asset_024_a_build_that_fails_leaves_an_earlier_build_as_it_was` in `crates/vibe-engine/tests/project_packs.rs` checks the last sentence of criterion 4.

Criterion 8: `req_asset_024_a_build_warns_of_each_absolute_name_of_a_scene`, `req_asset_024_a_build_does_not_warn_of_names_against_the_project` and `req_asset_024_a_build_warns_of_a_name_that_begins_with_a_drive` in `crates/vibe-engine/tests/absolute_names.rs`; the lines of `Game::run` and the Console by `req_asset_024_the_console_shows_the_absolute_names_of_a_build_as_warnings` in `crates/vibe-editor/tests/build_game.rs`.

Criterion 9: the tests named `req_asset_024_*` in `crates/vibe-engine/tests/declared_by_game.rs`, with a game on a temporary project. A model with its pictures is found by the same code as for the engine's components, and is not tested for a component of a game.

## Notes

The runtime scenes are kept in `.vibe/Built/Scenes` of the project, so that the next build builds again only what changed (REQ-SCENE-030). Worlds are not built in parts here (ADR-0034, "Not decided here").

### As built (issue #1298): the assets that only the code names

Criterion 7. Before it, `Game::build_packs` gave the build step of REQ-ASSET-012 an empty list for these assets, so a model that only the code of a game loads was missing from the build, and the build said nothing.

The game names them in its setup, and not in the project file (ADR-0034, amendment of 2026-12-25). An asset that the code names and that the game did not give to `Game::assets_named_by_code` is still not in the pack: the build cannot find such a name, because the code can make it while it runs. The game of the build then fails to load it, and says so in its log.

### As built (issue #1366): the names are checked, and a build that fails writes no pack

The last sentence of criterion 4, and in criterion 7 the names that a build refuses. They came from a review of the code of issue #1298.

**The names.** `Game::build_packs` gives the list to the build step of REQ-ASSET-012, which refuses a name that is absolute or that leaves the folder of the project (`SceneAssetsError::OutsideTheRoot`) and a scene (`SceneAssetsError::ListedScene`). The kind of a name is told by its ending only. Why the list refuses a name that a scene may have is in ADR-0034, amendment of 2026-12-25.

**The order of a build.** The pack of scenes was written first, and the assets were read after it. A name that was wrong, or an asset of a scene that was missing, then left a new pack of scenes beside the pack of assets of an earlier build, and a game ran on both. Now every runtime scene is built, the assets of the scenes are found and the list is read and checked first. Then the pack of assets is written, which reads every file before it writes, and the pack of scenes last, whose scenes are built already.

**What a build that fails still writes.** No file of a pack. The runtime scenes that the build keeps in `.vibe/Built/Scenes` of the project are written while the scenes are built, so a build that fails later has written them; the next build takes them from there. The folder of the build, when it is not there: it is not made when a scene cannot be built, when a model or a sheet cannot be read, or when a name of the list is refused. A file of another kind that cannot be read, such as a picture or a sound that a scene or the list names, is found after the folder is made, and the folder stays empty.

**What is left.** The file system can stop a build between the two packs, for example a full disk: the folder then has a new pack of assets and the pack of scenes of the earlier build. The editor builds into an empty folder and removes it when a step fails (ADR-0034), so its builds do not meet this.
