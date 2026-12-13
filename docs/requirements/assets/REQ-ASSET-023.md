# REQ-ASSET-023: A game opens the scene that the editor names in place of its start scene

| Field | Value |
|---|---|
| ID | REQ-ASSET-023 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #608; `docs/decisions/ADR-0033-play-starts-the-program-of-the-game.md`; G8 of `devlog/roadmap/demo-game.md` |
| Crates | `vibe-engine` |

## Requirement

A game made with `Game` SHALL start on the scene file that the environment variable `VIBE_START_SCENE` names, in place of the initial scene that the game or its project gives, so that the editor can play the scene that is open.

## Rationale

Play writes the open scene, saved or not, into the project's `.vibe/` folder and starts the program of the game on it (ADR-0028, ADR-0033). A game took its first scene from its project (REQ-ASSET-021) or from `Game::scene`, and had no way to be given another one without code of its own.

## Acceptance criteria

1. With `VIBE_START_SCENE` naming a scene file, the world of the game has that scene after its first update, whether the game gave an initial scene or not, and whatever the order of the calls of the builder.
2. Without the variable, or with it empty, the initial scene is the one that the game gave.
3. Everything else that the game set stays: its project, its asset root, its components and its systems.
4. The name of the variable is the public constant `vibe_engine::START_SCENE`.
5. The file is read from the disk also when the game reads its scenes from a pack (`Game::scene_pack`).

## Verification

`req_asset_023_the_named_scene_is_opened_in_place_of_the_initial_one` in `crates/vibe-engine/src/game/start_scene.rs` checks criteria 1 and 2, and `req_asset_023_the_named_scene_is_read_from_the_disk_with_a_pack_of_scenes` criterion 5, with `Game::into_app` and `App::update`, without a window, by giving the value of the variable to the game, so that the test does not change the environment of the other tests. Criterion 3 is by inspection: the variable changes only the initial scene. `crates/vibe-editor/tests/play_game/` starts a program with the variable that the editor sets (REQ-EDITOR-078).

## Notes

The variable is read by `Game::into_app`, and so by `Game::run`, in every build of every game made with `Game`, as `VIBE_WRITE_COMPONENT_TYPES` is (ADR-0033). A program that the game starts inherits it; a game that starts another game removes it from that program's environment.
