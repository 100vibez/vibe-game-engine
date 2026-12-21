# REQ-SCENE-053: A game names in `Game` the world that it starts with

| Field | Value |
|---|---|
| ID | REQ-SCENE-053 |
| Area | Scene |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #715; REQ-SCENE-037, which left it to later work, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/715#issuecomment-7897073561) |
| Crates | `vibe-engine` |

## Requirement

A game SHALL be able to name in `Game` a world that the engine opens when the game starts, as a system opens a world, with a request that the game reads from its first startup system on and a failure that is reported where the failure of a first scene is.

## Rationale

`Game::scene`, `Game::scene_embedded` and `Game::scene_document` give a game its first scene. It is the first request of `Scenes` (`Scenes::initial`), and it is spawned whole before the startup systems of the game run (REQ-SCENE-008, REQ-SCENE-025). If it fails, the resource `InitialSceneError` has the error (REQ-SCENE-002). A world is opened only by a system, with `Worlds::open` (REQ-SCENE-037). Its always loaded part is put into the running world over some frames when it comes from a pack (REQ-SCENE-039, criterion 10).

So a game whose first level is a world needs a startup system of its own to open it. `Scenes::initial` is then `None`. A failure of that world is in the state of the request that the startup system keeps, and not in `InitialSceneError`, where a game looks for a failed first scene. REQ-SCENE-037 lists this as a limit: "`Game` has no world as its first scene: a startup system opens it."

## Acceptance criteria

1. `Game::world(path)` names a world by the path of its text scene, as `Worlds::open` does.
2. The world is the first request of `Worlds`. `Worlds::initial()` gives it, from the first startup system on. It is `None` for a game that names no world.
3. Every startup system of the game finds the request in the state `Waiting` and no entity of the world. This holds with a pack and without one.
4. From the first frame on, the world is opened as if the first startup system had called `Worlds::open` with the same path. Frame by frame, the game has the same entities, the same state of the request, the same cells and the same answer of `Worlds::is_ready`. With a pack, the always loaded part arrives over frames as REQ-SCENE-039 has it. Without a pack, the text scene is spawned whole in the first frame, before the systems of the game.
5. A world that cannot be opened makes the request `Failed` with the error. In the frame in which that happens, and before the systems of the game run, the engine inserts `InitialSceneError` with the same error. The error is written to the log once. Nothing of the world is in the running world.
6. A game has one first scene or world. Of `Game::scene`, `Game::scene_embedded`, `Game::scene_document`, `Game::world`, and `Game::project` with a project that names a start scene, the one that is called last sets what the game starts with. A game that starts with a world has no initial scene: `Scenes::initial()` is `None`, and nothing is loaded before the startup systems.
7. With `VIBE_START_SCENE` naming a scene file, the game starts on that scene as REQ-ASSET-023 has it, and opens no world. `Worlds::initial()` is then `None`.
8. A system of the game closes the world with `Worlds::close`, as any world is closed. `Scenes::change_to` does not close it (REQ-SCENE-037).

## Verification

Tests named `req_scene_053_*`. Those of criteria 1 to 6 and 8 are in `crates/vibe-engine/tests/initial_world.rs`. Each runs a `Game` turned into an app with `Game::into_app`, without a window, and updates it frame by frame. The world is the yard of `crates/vibe-engine/tests/town_pack/yard.rs`, in a pack read through the gate of the tests of REQ-SCENE-039, or as a text scene on the disk.

- **Criteria 1 to 3.** `startup_systems_find_the_world_waiting` checks the world with a pack and without one. Two startup systems each record `Worlds::initial()`, the state `Waiting` and no entity. The test then opens the world with its walls. A game that names no world has `None`.
- **Criterion 4.** `the_world_opens_as_if_the_first_startup_system_opened_it` compares the game with the same game whose first startup system opens the world. Each frame of both is recorded with a budget of zero: the names, the state, the loaded cells and `is_ready`. A load point placed by a startup system makes the cell load too. Frames that repeat the one before are recorded once, because the number of frames that a read on the thread takes is not fixed. The sequences are equal, and the walls arrive one in each frame.
- **Criterion 5.** `a_world_that_fails_is_the_initial_scene_error` uses a world that the pack does not have, and a text scene that is missing. A system of the game reads both the state and `InitialSceneError` in each frame. They appear in the same frame, with the same `Arc` of the error. The log has one line saying that the world is not opened, and the running world has no entity.
- **Criterion 6.** `the_last_scene_or_world_named_is_the_start` calls the builder in both orders, and again with `Game::scene` between two calls of `Game::world`. `Game::project` sets the same field as `Game::scene` and is not tested apart.
- **Criterion 7.** `req_scene_053_the_scene_of_the_editor_opens_no_world` is in the tests module of `crates/vibe-engine/src/game/start_scene.rs`. It gives the value of `VIBE_START_SCENE` to the game as the `req_asset_023_*` tests do.
- **Criterion 8.** `a_system_closes_the_world_and_a_change_of_scene_does_not`.

## Notes

**What the startup systems see** (criterion 3) is the choice that this requirement makes. It is the opposite of REQ-SCENE-008 for a scene, and it is on purpose:

- From a pack, the always loaded part is read on a thread and put in within a budget so that it does not stop a frame (REQ-SCENE-039). Loading it whole before the startup systems would make that wait at the start, the stop that REQ-SCENE-039 was written against, and the game could not draw anything while it lasts.
- Without a pack the text scene could be spawned before the startup systems. A startup system would then find the world during development and not in the build with a pack. Criterion 3 gives the same answer in both.

A game finds what it needs in its systems once `Worlds::state(initial)` is `Open`, or once `Worlds::is_ready(initial)` is true for the cells around its load points. A startup system can spawn the load points, and the cells near them are asked for from the frame in which the world is open (REQ-SCENE-039). REQ-SCENE-008 is unchanged: it is about an initial scene, and a game that starts with a world has none.

The maintainer chose startup systems that see the waiting request and no world entities, avoiding a synchronous load of the always-loaded part.

**Where a failure is reported** (criterion 5) is `InitialSceneError`, the resource of a failed first scene. Its field `error` is an `Arc<SceneError>`, the same type that `WorldState::Failed` holds. A game that looks for it finds the failure of what it started with, scene or world. With a pack the failure can come some frames after the start, when the thread has read the header. Without a pack it comes in the first frame. In both cases it comes after the startup systems, unlike REQ-SCENE-008, criterion 5, for a scene.

**The names.** The entry points are `Game::world` and `Worlds::initial`. A startup system can turn layers on (REQ-SCENE-038).

**A cell that fails** in the world that the game starts with is a failed cell as REQ-SCENE-037 has it. It does not insert `InitialSceneError`, which is about the request of the world. That a failed cell is tried again is issue #714.

**Play in the editor.** With `VIBE_START_SCENE` the game starts on a scene and opens no world (criterion 7). So the restart of the scene of Play in the Viewport (REQ-CORE-025) works on that scene as before.

The implementing pull request also changes the documentation of `InitialSceneError`, which speaks of a scene given to `Game::scene`, `Game::scene_embedded` or `Game::scene_document` only.

Not part of this requirement:

- A project file that names a world as its start scene (REQ-ASSET-021). `Game::project` gives a scene as before.
- Play in the editor on a world that is open (REQ-ASSET-023). The editor names a scene file, and the game starts on it as a scene.
- A game that starts with several worlds, or with a scene and a world. A startup system opens the others as before.

When this is built, the limit "`Game` has no world as its first scene" in the "As built" section of REQ-SCENE-037 is taken out by the same pull request.
