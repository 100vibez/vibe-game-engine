# REQ-SCENE-039: Loading a cell does not stop a frame

| Field | Value |
|---|---|
| ID | REQ-SCENE-039 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

The engine SHALL read and decode a cell off the main thread, and SHALL put its units into the running world within a budget of time for each frame.

## Rationale

A runtime scene of a pack is read, expanded, checked and spawned on the main thread, in one frame (REQ-SCENE-031). For the first scene of a game that is a wait at the start. For a cell that appears while the player moves it is a stop that the player sees. The files of assets are already read and decoded on threads, and taken into the world within a budget (REQ-ASSET-009). The entities of a scene are not.

## Acceptance criteria

1. While the reader of a cell has not returned, frames go on, and the state of the cell is loading.
2. Reading a cell, expanding it, checking its hash and decoding it happen off the main thread.
3. In each frame the engine puts units of the cells that are ready into the running world until the budget is used. It puts at least one unit, so that loading always moves on.
4. The budget is a setting that a game can change. Its default is stated in the documentation of the setting.
5. With a budget of zero and a cell of five units, one unit appears in each of the next five frames.
6. A unit appears whole: every entity of it, with its components and its parents, in one frame. No system sees a part of a unit.
7. Units appear at one point of the frame, before the systems of the game run. A system never sees an entity appear between two of its own reads in one frame.
8. The state of a cell becomes loaded in the frame in which its last unit appears.
9. A cell that is no longer wanted before it is loaded is dropped: its units that appeared are removed, and the others never appear.
10. The always loaded part of a world is loaded in the same way when the world is opened. The state of the request says when it is there.

## Verification

Tests named `req_scene_039_*` in `vibe-engine`, with a `vibe_core::App`, no window, and a reader of the pack behind a gate that the test opens, as the tests of REQ-ASSET-013 have: frames while the gate is closed; the units in the world after each frame, with a budget of zero and with a large one; a system that reads the entities twice in a frame; a cell that is dropped while it loads. Criterion 2 is an inspection of the code, together with the test of criterion 1.

A measurement, stated in this file when the requirement is built: a load point that crosses a world of 100 000 entities, with the longest frame while cells load and the longest frame of the same path with everything loaded before.

### As built (issue #591)

The parts of a world of a pack are read on a thread and put into the running world unit by unit, within a budget: criteria 1 to 10. Criterion 6 did not hold in one case then, which issue #604 (REQ-SCENE-040) closed for a cell and issue #662 for the always loaded part. The status was `Accepted` until issue #707, for a limit in milliseconds that the notes left to the maintainer.

**The thread.** `Worlds` of `vibe-engine` has one thread, `vibe-worlds`, which is started with the first read. A read is the header of a world with its always loaded part, or one cell: the bytes are read from the pack, expanded, checked against their hash and decoded there, and a part is divided into its units there. The reads are done in the order in which they were asked for, and the engine asks for the cells of a frame the nearest first. The entities of the always loaded part that carry a setting of the scene are found there too. A read that panics fails its part and not the thread. When the thread cannot be started, a read is done on the main thread, in the frame that asks for it.

**The units of a part** are those of the build step (REQ-SCENE-034): `RuntimeScene::into_units` of `vibe-scene` gives each entity without a parent in the part, with every entity of the part under it, in the order of the part. Since issue #604 the units that a reference joined are one unit (REQ-SCENE-040). `SceneSpawner::spawn_runtime_unit_reporting` puts one unit into a world, as a spawn of its own or as more of a spawn that is there. So a cell is one spawn, as before.

**In each frame**, in the phase `Input`, after the requests for scenes and before the systems of the game: the requests for worlds are done; what the thread has read is taken; units are put into the running world; then the cells are compared with the load points, the cells that are no longer wanted are removed or dropped, and the cells that are wanted are given to the thread.

**The budget** is `WorldLoadSettings::budget`, 2 milliseconds by default, as the budget of assets is (REQ-ASSET-009). The engine reads it in every frame. Units are put one after another until the time is used, and at least one in a frame. A unit is not divided, so one unit that takes longer than the budget makes a longer frame. First come the always loaded parts of the worlds that are being opened, in the order of the requests, and then the cells, the nearest to a load point first.

**States.** A world is `Waiting` until the last unit of its always loaded part is in the running world; then it is `Open`. Its cells are asked for from that frame on. A cell is `Loading` from the frame that asks for it until the frame in which its last unit appears; then it is `Loaded`. A part without an entity is a spawn without one. `Worlds::is_ready(request)` says whether the world is open and none of its cells is loading (REQ-SCENE-037, criterion 10).

**A cell that is no longer wanted** before it is loaded, at the remove distance of REQ-SCENE-037, is `NotLoaded` again in that frame: its units that are in the running world are removed, and what the thread reads of it later is passed over. A world that is closed while it loads leaves nothing in the same way.

**A unit that cannot be spawned** fails its part: what is in the running world of the part is removed. A cell is then `Failed`, and an always loaded part fails the world.

**A component that names a later unit** was the one case in which criterion 6 did not hold. Issue #662 closed it; see "As built (issue #662)" below.

**Without a pack**, a world is read from its text scene and spawned in one frame, on the main thread, as before. **A scene that is not a world** (`Scenes`, `Game::scene`) is also read and spawned in one frame.

**The reader of the pack.** `Game::scene_pack_from(reader)` gives the game a pack through an `AssetReader`. The tests put their gate in front of it.

**Limits.**

- Removing a cell is done in one frame, and so is closing a world. The measurement below has what it cost.
- The always loaded parts are put before any cell. A world with a large always loaded part that is opened while another world is open holds the cells of that world back until it is open.
- One thread reads. A cell that is slow to read holds back the cells after it.
- A target without threads has no thread to start: every read is then done on the main thread, whole, in the frame that asks for it. The putting stays within the budget. This was not run.
- The settings of the scene that the always loaded part carries become resources when the part is read, before its entities appear.

**The measurement.** `crates/vibe-engine/tests/world_crossing.rs`, in a release build, on the machine of the session (Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz, 15 GB of memory), one run of each line. The world has 100 000 entities in 20 000 units: a cube with four entities under it, each with a component of the game. The game has no window and no renderer, so a frame is the systems of a game without them. The load point goes along the middle of the field, 4 units in each frame, and each frame is given 1/60 of a second. The grid and the distances are the default ones.

| Field | Run | Median frame | 99 of 100 frames under | Longest frame | What the longest frame did |
|---|---|---|---|---|---|
| 3200 units, 676 cells of 148 entities | Cells load on the way, budget 2 ms | 0.06 ms | 0.47 ms | 1.8 ms | Two cells became loaded |
| | Cells load on the way, no budget | 0.06 ms | 0.69 ms | 2.1 ms | Nothing of the world |
| | Everything loaded before | 0.36 ms | 2.8 ms | 7.4 ms | Nothing of the world |
| 1000 units, 64 cells of 1563 entities | Cells load on the way, budget 2 ms | 0.05 ms | 2.3 ms | 2.3 ms | Two cells were removed; the longest frame that put units was 2.3 ms too |
| | Cells load on the way, no budget | 0.05 ms | 3.3 ms | 3.8 ms | Two cells became loaded |
| | Everything loaded before | 0.23 ms | 0.35 ms | 0.38 ms | Nothing of the world |

"No budget" is a budget of 10 seconds: everything that was read is put in one frame, as a cell was before this requirement was built, but still read on the thread.

What the numbers say:

- With cells of about 150 entities the budget is never used up: a cell is in the running world in the frame after the one that asks for it. With cells of about 1500 entities a cell takes at most two frames, and a frame that puts units stays at the budget and a little over it, 2.3 ms.
- A frame in which nothing of the world happens took 2.1 ms in one run and 7.4 ms in another. So the longest frame of one run says nothing finer than a few milliseconds on this machine, and the column of 99 in 100 is the steadier one.
- Putting the whole world of 100 000 entities into the running world took 145 to 189 ms from the request, with frames that follow each other at once.
- Removing a cell was the long frame before a change of this issue: two cells of about 1500 entities each took 28 to 58 ms in one frame. `SceneSpawner::despawn` looked for each entity of the world that has a parent in a list of the entities of the spawn. It now looks in a set, and the same frame takes 2.3 ms. Removing is still done in one frame and is not under the budget; with these cells it costs about what the budget allows for loading.
- No world with a renderer, with models or with physics was measured, and no other machine.

Tests: `crates/vibe-engine/tests/world_loading.rs` and `crates/vibe-engine/tests/world_parts.rs`, with the world and the gate of `crates/vibe-engine/tests/town_pack/yard.rs`, and `crates/vibe-scene/tests/world_spawn.rs` for the units. The measurement is `crates/vibe-engine/tests/world_crossing.rs`, which is ignored and run by hand.

### As built (issue #662)

Criterion 6 holds in the always loaded part too. Nothing else of the requirement changed. The status stayed `Accepted` then, for the limit in milliseconds.

**The case.** An entity that is always loaded for its size, for a mark or for a component is a unit of its own in the always loaded part. A component of it can name another entity of that part (`EntityRef`). The two were put into the running world in two frames, and the component was left out until the last unit of the part was there. A system could see the entity without that one component while the world was `Waiting`.

**In the build step.** The build notes each entity with each entity that a component of it names (since issue #686 in the runtime scene of the whole world, REQ-SCENE-044). `BuiltWorld::build` gives the always loaded part every such pair of two entities that are both always loaded, in `RuntimeScene::together`, in the order of the scene. `RuntimeScene::into_units` makes their units one unit, as it does for a joined unit of a cell (REQ-SCENE-040). So the two appear in one frame, and the component is there in that frame. Each of the two is still always loaded for its own reason: `WorldParts::always_loaded` and `WorldParts::references` did not change.

**In a game.** No component of a built world waits for a later unit now. The code that read such a component again is removed: `SceneSpawner::spawn_runtime_components_reporting` of `vibe-scene`, and what `Worlds` kept for it. A component that names an entity that is not in the running world is left out, with a warning in the log, as in every scene.

**The version.** A pack that was built before does not say this for its always loaded part, and the game would leave such a component out for good. So `WORLD_HEADER_VERSION` is 3: a world of an older pack is refused with the message of REQ-SCENE-036, criterion 8, and is built again. The form of the header did not change.

**Limits.**

- Entities of the always loaded part that name each other, directly or through others, are one unit, and a unit is not divided. Many such entities make one long frame while the world is `Waiting`. Nothing limits this, and it was not measured.
- A world that is opened from its text scene, without a pack, is spawned in one frame as before.

Tests: `req_scene_039_always_loaded_entities_that_name_each_other_appear_together` in `crates/vibe-engine/tests/world_parts.rs`, a game with a pack, with a budget of zero and with a large one; `req_scene_039_always_loaded_entities_that_name_each_other_are_one_unit` and `req_scene_039_no_unit_of_the_always_loaded_part_waits_for_another` in `crates/vibe-scene/tests/world_references/loaded.rs`. A header of version 2 is refused in `req_scene_036_a_header_of_another_version_is_refused` of `crates/vibe-engine/tests/world_pack.rs`.

### Status (issue #707)

The maintainer decided on 2026-12-14 that the status is `Verified`, with no limit in milliseconds. A limit is not one of the criteria. The ten criteria are built and have the tests that the two sections above name. Nothing of the code or of the criteria changed for it.

## Notes

No limit in milliseconds is set here. ADR-0011 leaves the limits to these requirements, "from measurements of this engine". The measurement above is of a game without a window and without a renderer, on one machine. A limit can be set as a new criterion when a world with a renderer has been measured.

The models and pictures that the entities of a cell name are loaded as for any entity (REQ-ASSET-009). A cell is loaded when its entities are in the world; their assets can still be loading. A game waits for them with the marks of REQ-ASSET-007.

Removing a cell is done in one frame. If the measurement shows that this is long, the budget has to cover it too, and this requirement changes.

Which threads do the work, those that read assets or others, is left to the design.

A target without threads, such as the web, is not set here. The study did not try it. There the same work has to be cut into pieces on the main thread.
