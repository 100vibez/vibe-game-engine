# REQ-SCENE-031: A game loads its scenes from a pack by the same names

| Field | Value |
|---|---|
| ID | REQ-SCENE-031 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #444; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

A game that is given a pack of runtime scenes SHALL load every scene from it, by the names that it uses for text scenes.

## Rationale

A game names its first scene and asks for others by path (REQ-SCENE-025). If a shipped game had to name its scenes in another way, the code of the game would differ between development and shipping, and the difference would be tested only at the end.

## Acceptance criteria

1. A game is given a pack by a setting. Its first scene and every scene that it asks for through `Scenes` are then read from the pack.
2. A game without that setting reads text scenes as today. No other code of the game changes between the two.
3. A name that the pack does not have makes the request fail, with an error that names the scene and the pack. The text file is not read in its place.
4. A pack that is refused (REQ-SCENE-029) makes the request fail in the same way, and the first scene gives the error of REQ-SCENE-002.
5. The pack can be given as a file and as bytes in memory, so that a game on the web can carry it.
6. The requests keep their order and their point in the frame (REQ-SCENE-025).

## Verification

Tests named `req_scene_031_*` in `vibe-engine`: the tests of REQ-SCENE-025 run a second time with a pack that the test builds first; a name that is missing; a pack with another stamp.

## Notes

Reading and decoding a scene off the main thread, within a budget for each frame, is step 3.

Which pack a game is given, and how a shipped game finds it beside the program, is not set here.

### As built (issue #526)

All six criteria are built, so the status is `Verified`.

**The setting (criteria 1 and 5)** is `Game::scene_pack(pack, index)` for the two files that `build_scene_pack_files` writes, and `Game::scene_pack_bytes(pack, index)` for a pack in memory. The pack is opened once, when the game is put together, with the component registry of the game (REQ-SCENE-029).

**The name of a scene** is the path that the game gives: to `Game::scene`, and in `SceneSource::File` to `Scenes::load` and `Scenes::change_to`. With a pack, that path is looked up in the pack, in the one spelling of an asset name, and no scene file is opened. So the build step has to be given the same paths as the game uses.

**A scene that the game carries itself** (`Game::scene_embedded`, `Game::scene_document`, `SceneSource::Embedded`, `SceneSource::Document`) has no name. It is spawned from its text, with a pack as without one.

**Spawning.** A scene of the pack is checked and spawned as a runtime scene (REQ-SCENE-028). Its settings, `AmbientLight` and `FogSettings`, become resources of the world as those of a text scene do (REQ-RND-032), read from the entities that the scene has itself. The requests, their order and their point in the frame are those of REQ-SCENE-025: the code that does them is the same, and only the reading and the spawning of one scene differ (criterion 6).

**A name that the pack does not have (criterion 3)** gives the state `Failed` with `SceneError::FromPack`, which has the name of the scene, the pack (its file, or `in memory`) and the error of the reader of the pack, a `PackedSceneError`. A test puts a valid text scene at that path, and it is not read.

**A pack that is not opened or is refused (criterion 4)** is written to the log once, when the game is put together. Every scene with a path then fails with `SceneError::FromPack`, whose error is the reason: for a refused pack, `PackedSceneError::Refused` with the difference that REQ-SCENE-029 names. The first scene gives `InitialSceneError` with the same error.

**What differs for a game (criterion 2).** A game changes one line, the setting. One thing that a game can see is not the same: the resource `SceneDocument`, which is the text of the scene that was loaded last, is not there for a scene of the pack, because the text is not in the pack.

**Scenes and assets** stay two packs with two settings, `Game::asset_pack` and `Game::scene_pack`. One pack with both is not built.

Not built here: an instance that a game spawns from code with `SceneSpawner::spawn_instance` reads its text source as before. A game cannot reach the pack that it was given to read a runtime scene for `spawn_runtime_instance`.

**Different from the text of "Verification".** The tests of REQ-SCENE-025 were not changed to run two times. New tests go over the same ground with a pack, with the same scenes, the same plan of requests and the same helper code. The two failures of REQ-SCENE-025 that a pack cannot have, a text that is no scene and a scene with a parent that is missing, are refused by the build step and are not in a pack; with a pack the failures are a name that is missing, a pack that is refused and an id that is in the world.

Tests: `req_scene_031_*` in `crates/vibe-engine/tests/scenes_from_pack/mod.rs`, which is part of the test program `scene_requests`.
