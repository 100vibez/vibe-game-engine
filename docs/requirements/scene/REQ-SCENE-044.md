# REQ-SCENE-044: A game asks for a scene to be loaded without stopping a frame

| Field | Value |
|---|---|
| ID | REQ-SCENE-044 |
| Area | Scene |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #686; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md`; criterion 11 amended by ADR-0166 (issue #909) |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

When a game asks for it, the engine SHALL read and decode a scene that is not a world off the main thread, and SHALL put its units into the running world within a budget of time for each frame.

## Rationale

`Scenes::load` reads a scene from the pack, expands it, checks it, decodes it and spawns it on the main thread, in one frame (REQ-SCENE-025, REQ-SCENE-031). REQ-SCENE-025 says that the entities exist before the systems of the next frame run, and games count on it. For a large level that frame is a stop that the player sees. A world has a thread and a budget for this (REQ-SCENE-039). A scene that is not a world had neither.

The maintainer chose on 2026-12-14 that this is a request of its own, which a game asks for, and that `Scenes::load` and `Scenes::change_to` stay as they are.

## Acceptance criteria

1. A system asks for a scene to be loaded in the background, next to the scenes that are loaded. The request has a state that a system reads: loading, loaded with the spawn, or failed with the error.
2. For a scene with a path, in a game that was given a pack: while the reader of the scene has not returned, frames go on, and the request is loading. Reading the scene, expanding it, checking its hash, decoding it and checking it happen off the main thread.
3. Background scenes, parts of worlds and gradual removal share one budget (REQ-SCENE-039, REQ-SCENE-054). At least one ready unit runs each frame.
4. With a budget of zero and a scene of five units, one unit appears in each of five frames. This applies when only that scene is ready for work.
5. A unit is an entity without a parent with everything under it. Two of these are one unit when a component of the one names an entity of the other. A unit appears whole: every entity of it, with its components and its parents, in one frame. An entity that a component of a loaded entity names is loaded.
6. Units appear at one point of the frame, before the systems of the game run.
7. The request becomes loaded in the frame in which the last unit appears. The settings of the scene become resources in that frame.
8. The world is then the one that `Scenes::load` gives for the scene: the same entities, with the same ids, components, parents and order of children, in one spawn, and the same settings.
9. A scene that cannot be read, and a unit that cannot be spawned, fail the request. The error is in the state and is written to the log once. The world is as it was before the request: the units that appeared are removed.
10. A request to remove a scene that is loading drops it: its units that appeared are removed, the others never appear, and the request is removed. A change of scene (`Scenes::change_to`) drops it in the same way.
11. A scene from text or from a document, and every scene of a game without a pack, is read, checked and divided into its units on the thread too, through the `AssetReader` of the game for a file, and its units are put as criterion 3 has it.
12. `Scenes::load`, `Scenes::change_to` and the first scene of `Game` are as REQ-SCENE-025 has them.

## Verification

Tests named `req_scene_044_*` in `vibe-engine`, with a `vibe_core::App`, no window, and a reader of the pack behind a gate that the test opens, as the tests of REQ-SCENE-039 have: frames while the gate is closed, and the thread of the read; the entities in the world after each frame with a budget of zero; a system that reads the entities early and one that reads them late in a frame; the world of the request compared with the world that `Scenes::load` gives in another game; a scene that the pack does not have and a unit whose id is taken; a scene that is removed while it is read and while its units are put; a change of scene meanwhile; a scene from a document. Tests of the same name in `vibe-scene` for the units of a runtime scene and for the spawner. Criterion 2 is an inspection of the code together with the test of the thread. Criterion 12 is the tests of REQ-SCENE-025, which pass unchanged.

### As built (issue #686)

**The request** is `Scenes::load_in_background(scene)`. It gives a `SceneRequest`, as `Scenes::load` does. Its state is `SceneState::Loading` from the frame in which the engine comes to it until the frame in which the last unit appears, and then `SceneState::Loaded` with the `SceneHandle`. `SceneState::is_loading` reads it. `Scenes::loaded` does not have a request that is loading.

**The thread** is the one that reads the parts of worlds (`vibe-worlds`, REQ-SCENE-039). A scene is one read: its bytes are read from the pack, expanded, checked against their hash and decoded there, the scene is checked as `Scenes::load` checks it before it spawns, and it is divided into its units there. The reads of scenes and of parts of worlds are done in the order in which they were asked for.

**The units.** `RuntimeScene::build` of `vibe-scene` gives every runtime scene, in `RuntimeScene::together`, each entity with each entity of the scene that a component of it names. `RuntimeScene::into_units` gives each entity without a parent with every entity under it, and makes one unit of two that such a pair joins. So no component of a unit names an entity of another unit. `SceneSpawner::spawn_runtime_unit_reporting` puts one unit into a world, as it does for a unit of a part of a world: as a spawn of its own or as more of a spawn that is there. That function lets a unit have a parent, and name an entity, that is in the world and not in the unit. A scene of a pack has neither: the thread checks that every parent is of the scene, and the build step leaves out a component that names an entity that the scene does not have, with a warning in its report. So the units give the world of the scene spawned whole.

**The form changed for it: `RUNTIME_SCENE_VERSION` is 5.** The fields are the same, and `together` is now filled for every scene. A pack of version 4 does not have the pairs, and its units would not be whole. It is refused by its stamp (REQ-SCENE-029), and is built again.

**In each frame**, in the phase `Input`, with the parts of worlds: what the thread has read is taken, and units are put into the running world until the budget (`WorldLoadSettings::budget`) is used. Of what was read and has units that wait, first come the always loaded parts of the worlds that are being opened, then the cells, the nearest to a load point first, and then the scenes that are loaded in the background, in the order of their requests.

**The settings of the scene** (`AmbientLight`, `FogSettings`) become resources in the frame in which the last unit appears, and not before. So a request that fails leaves them as they were.

**The order of the entities in the spawn** (`SceneSpawner::entities`) is that of the units, and inside a unit that of the scene. It is the order of the scene unless an entity is written apart from the entity that it is under, or two units were joined. Nothing else of the world differs from that of `Scenes::load`.

**Removing.** `Scenes::remove` of a request that is loading takes its units out of the running world and forgets what the thread reads of it later. The state is `SceneState::Removed`. `Scenes::change_to` does the same for every scene that is loading, when the new scene was read and found valid. For a loaded packed scene, `Scenes::remove_gradually` opts into REQ-SCENE-054.

**Without the thread.** A scene from text or from a document is not in the pack, and a game without a pack reads text scenes. These are loaded in the frame in which the engine comes to the request, as `Scenes::load` loads them, and are never `Loading`.

**`WorldParts`** no longer keeps the pairs for the always loaded part of a world (issue #662): `BuiltWorld::build` takes them from the runtime scene of the whole world, which has them now.

**Limits.**

- A scene whose entities are all under one entity is one unit. It is read off the main thread, and spawned in one frame.
- One reference between two large units makes one unit of them. Nothing reports it for a scene that is not a world.
- A unit is not divided, so one unit that takes longer than the budget makes a longer frame.
- One thread reads. A large scene that is read holds back the cells of an open world that were asked for after it.
- The scenes come after the cells of open worlds. While cells use the whole budget in every frame, a scene does not move on.
- While a scene is loading, its entities are in the running world without a handle that a game can ask for. A system that looks at all entities sees them.
- Ordinary `Scenes::remove` still takes one frame, including any units left during gradual removal.
- A change of scene in the background is REQ-SCENE-045 (issue #695).
- No time was measured. The times of REQ-SCENE-039 are for the same thread and the same budget, with the units of a world.

Tests: `crates/vibe-engine/tests/scene_in_background.rs` and `crates/vibe-engine/tests/scene_in_background_ends.rs`, with the scene and the helpers of `crates/vibe-engine/tests/town_pack/camp.rs`, and `crates/vibe-scene/tests/scene_units.rs`.

## Notes

The other ways that were looked at: to change `Scenes::load` for every scene of a pack, which changes criteria 1 and 3 of REQ-SCENE-025 for every game; and to say that a scene that must not stop a frame is opened as a world, which asks for load points and a grid for a scene that has no use for them.

A change of scene in the background needs a rule for the frames in which the old scene is there and the new one is partly there. It is not set here. REQ-SCENE-045 sets it.
