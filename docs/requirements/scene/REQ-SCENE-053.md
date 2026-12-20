# REQ-SCENE-053: A game names in `Game` the world that it starts with

| Field | Value |
|---|---|
| ID | REQ-SCENE-053 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #715; REQ-SCENE-037, which left it to later work |
| Crates | `vibe-engine` |

## Requirement

A game SHALL be able to name in `Game` a world that the engine opens when the game starts, as a system opens a world, with a request that the game reads from its first startup system on and a failure that is reported where the failure of a first scene is.

## Rationale

`Game::scene`, `Game::scene_embedded` and `Game::scene_document` give a game its first scene. It is the first request of `Scenes` (`Scenes::initial`), and it is spawned whole before the startup systems of the game run (REQ-SCENE-008, REQ-SCENE-025). If it fails, the resource `InitialSceneError` has the error (REQ-SCENE-002). A world is opened only by a system, with `Worlds::open` (REQ-SCENE-037). Its always loaded part is put into the running world over some frames when it comes from a pack (REQ-SCENE-039, criterion 10).

So a game whose first level is a world needs a startup system of its own to open it. `Scenes::initial` is then `None`. A failure of that world is in the state of the request that the startup system keeps, and not in `InitialSceneError`, where a game looks for a failed first scene. REQ-SCENE-037 lists this as a limit: "`Game` has no world as its first scene: a startup system opens it."

## Acceptance criteria

1. `Game::world(path)` names a world by the path of its text scene, as `Worlds::open` does. `Game::world_with_layers(path, layers)` names it with the layers of those names on from the start, as `Worlds::open_with_layers` does.
2. The world is the first request of `Worlds`. `Worlds::initial()` gives it, from the first startup system on. It is `None` for a game that names no world.
3. Every startup system of the game finds the request in the state `Waiting` and no entity of the world. This holds with a pack and without one.
4. From the first frame on, the world is opened as if the first startup system had called `Worlds::open` with the same path and layers. Frame by frame, the game has the same entities, the same state of the request, the same cells and the same answer of `Worlds::is_ready`. With a pack, the always loaded part arrives over frames as REQ-SCENE-039 has it. Without a pack, the text scene is spawned whole in the first frame, before the systems of the game.
5. A world that cannot be opened makes the request `Failed` with the error. In the frame in which that happens, and before the systems of the game run, the engine inserts `InitialSceneError` with the same error. The error is written to the log once. Nothing of the world is in the running world.
6. A game has one first scene or world. Of `Game::scene`, `Game::scene_embedded`, `Game::scene_document`, `Game::world`, `Game::world_with_layers`, and `Game::project` with a project that names a start scene, the one that is called last sets what the game starts with. A game that starts with a world has no initial scene: `Scenes::initial()` is `None`, and nothing is loaded before the startup systems.
7. With `VIBE_START_SCENE` naming a scene file, the game starts on that scene as REQ-ASSET-023 has it, and opens no world. `Worlds::initial()` is then `None`.
8. A system of the game closes the world with `Worlds::close`, as any world is closed. `Scenes::change_to` does not close it (REQ-SCENE-037).

## Verification

Tests named `req_scene_053_*`. Those of criteria 1 to 6 and 8 are in a new file, `crates/vibe-engine/tests/initial_world.rs`. Each of them runs a `Game` turned into an app with `Game::into_app`, without a window, and updates it frame by frame. The worlds are those of `crates/vibe-engine/tests/town_pack/`, and the reader of the pack is behind a gate that the test opens, as the tests of REQ-SCENE-039 have. The tests check:

- what a startup system records of the request, of `Worlds::initial()` and of the entities, with a pack and without one (criteria 2 and 3);
- the world after each frame, with a budget of zero, compared frame by frame with the same game that opens the world from its first startup system (criterion 4);
- a world with a layer on from the start (criterion 1);
- a world that the pack does not have, and a text scene that is missing, with `InitialSceneError` read in each frame and the log collected as `req_scene_025_a_failed_load_is_written_to_the_log_once` collects it (criterion 5);
- calls of the builder in both orders (criterion 6);
- a system that closes the world, and one that changes the scene (criterion 8).

The test of criterion 7 is in the tests module of `crates/vibe-engine/src/game/start_scene.rs`, next to the `req_asset_023_*` tests. It gives the value of `VIBE_START_SCENE` to a game that names a world, as those tests give it, and does not set the variable in the environment of a test program that runs other games.

## Notes

**What the startup systems see** (criterion 3) is the choice that this requirement makes. It is the opposite of REQ-SCENE-008 for a scene, and it is on purpose:

- From a pack, the always loaded part is read on a thread and put in within a budget so that it does not stop a frame (REQ-SCENE-039). Loading it whole before the startup systems would make that wait at the start, the stop that REQ-SCENE-039 was written against, and the game could not draw anything while it lasts.
- Without a pack the text scene could be spawned before the startup systems. A startup system would then find the world during development and not in the build with a pack. Criterion 3 gives the same answer in both.

A game finds what it needs in its systems once `Worlds::state(initial)` is `Open`, or once `Worlds::is_ready(initial)` is true for the cells around its load points. A startup system can spawn the load points, and the cells near them are asked for from the frame in which the world is open (REQ-SCENE-039). REQ-SCENE-008 is unchanged: it is about an initial scene, and a game that starts with a world has none.

The alternative that was looked at is to load the always loaded part whole before the startup systems, with a pack too. It is listed for the maintainer. It gives the startup systems what REQ-SCENE-008 gives them for a scene, and it brings back the stop at the start.

**Where a failure is reported** (criterion 5) is `InitialSceneError`, the resource of a failed first scene. Its field `error` is an `Arc<SceneError>`, the same type that `WorldState::Failed` holds. A game that looks for it finds the failure of what it started with, scene or world. With a pack the failure can come some frames after the start, when the thread has read the header. Without a pack it comes in the first frame. In both cases it comes after the startup systems, unlike REQ-SCENE-008, criterion 5, for a scene.

**The names** `Game::world`, `Game::world_with_layers` and `Worlds::initial` follow `Game::scene`, `Worlds::open_with_layers` and `Scenes::initial`. They are listed in the pull request for the maintainer. The issue asks for a world; `Game::world_with_layers`, a world with layers on from the start, goes beyond that and is listed as optional. Without it, a startup system turns the layers on (REQ-SCENE-038).

**A cell that fails** in the world that the game starts with is a failed cell as REQ-SCENE-037 has it. It does not insert `InitialSceneError`, which is about the request of the world. That a failed cell is tried again is issue #714.

**Play in the editor.** With `VIBE_START_SCENE` the game starts on a scene and opens no world (criterion 7). So the restart of the scene of Play in the Viewport (REQ-CORE-025) works on that scene as before.

The implementing pull request also changes the documentation of `InitialSceneError`, which speaks of a scene given to `Game::scene`, `Game::scene_embedded` or `Game::scene_document` only.

Not part of this requirement:

- A project file that names a world as its start scene (REQ-ASSET-021). `Game::project` gives a scene as before.
- Play in the editor on a world that is open (REQ-ASSET-023). The editor names a scene file, and the game starts on it as a scene.
- A game that starts with several worlds, or with a scene and a world. A startup system opens the others as before.

When this is built, the limit "`Game` has no world as its first scene" in the "As built" section of REQ-SCENE-037 is taken out by the same pull request.
