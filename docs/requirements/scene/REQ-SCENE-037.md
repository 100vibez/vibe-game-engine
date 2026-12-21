# REQ-SCENE-037: A game loads the cells near its load points and removes the others

| Field | Value |
|---|---|
| ID | REQ-SCENE-037 |
| Area | Scene |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

A game SHALL be able to open a world, and the engine SHALL keep in the running world the cells that are near the load points of the game, and no others.

## Rationale

A game loads a scene whole (`Scenes::load`), and all of it stays until the game removes it. The study measured a scene of a million entities: more than four seconds to read and spawn the text, and 2.6 GB for its document. A world can be larger than that only if what is in memory is the part around the places that matter to the game: the camera, a player, a place that the game is about to show.

## Acceptance criteria

1. A system asks for a world to be opened, by the name of its text scene, and reads the state of the request as it does for a scene (REQ-SCENE-025). An open world has its always loaded part in the running world.
2. A load point is an entity that the game marks. A game can have any number of them, and can add, move and remove them at any time.
3. A cell of level 0 is wanted when a load point is nearer than the load distance to the box around its units (REQ-SCENE-036), measured on the ground. The load distance is a setting of the game. For each level it is twice that of the level under it.
4. A wanted cell is loaded: its units are spawned. If a cell becomes wanted during removal, finish removing it before requesting a fresh copy (REQ-SCENE-054).
5. A loaded cell stays until no load point is nearer to it than the remove distance. The remove distance is larger than the load distance, by a setting. So a load point that moves to and fro over a border does not load and remove a cell each time. At removal distance, start gradual removal under REQ-SCENE-054.
6. With no load point, only the always loaded part remains after removal finishes.
7. Of two wanted cells, the one that is nearer to a load point is loaded first.
8. The entities of a loaded cell are one spawn (REQ-SCENE-023): they carry its handle and are in the map of ids. Removing a cell removes its entities that are still alive, wherever they are then. An entity that the game made in code stays.
9. A cell that is loaded a second time is as the build made it. What the game changed in it is not kept.
10. A system reads the state of each cell: not loaded, loading, loaded, being removed, or failed with the error. It also reads one value that says whether the world is ready, so that a game can wait before it shows a place. A failed cell alone does not delay readiness. Clearing a failure holds readiness until at least the next check of the cells (REQ-SCENE-052). A cell being removed delays readiness only when wanted again, including its last removal frame.
11. A cell that cannot be read, or whose bytes are not valid, is failed and written to the log once per failure. Only an explicit request can clear the failure while the world is open (REQ-SCENE-052). The world stays open and the other cells are loaded.
12. With every cell loaded and every layer on, the running world has the entities and the components of the text scene that is spawned whole. A test compares the two as REQ-SCENE-028 does.
13. Closing a packed world removes cells before the always loaded part under REQ-SCENE-054. A new opening of that entry waits for the frame after close completes.
14. A game that has no pack opens the world from its text scene. The whole scene is spawned, without the units of layers that are off, and load points have no effect. So a game runs during development without a build (ADR-0011, line 1).

## Verification

Tests named `req_scene_037_*` in `vibe-engine`, with a `vibe_core::App`, no window, and a world of some cells on two levels: a load point that is moved in steps across the world, with the set of loaded cells after each step; two load points; none; a point that goes to and fro over a border; an entity that the game moved out of its cell and one that it made in code, when the cell is removed; a cell with damaged bytes; every cell loaded, compared with the text scene; the same game with and without a pack.

### As built (issue #584)

A game opens a world and its cells follow the load points: criteria 1 to 14. Since issue #648 a world can have layers (REQ-SCENE-035), and a layer is off until the game turns it on: a world from a pack reads no entry of a layer that is off, and a world from its text scene is spawned without the content of such a layer (criterion 14, `req_scene_035_a_game_has_none_of_the_content_of_a_layer` and `req_scene_035_a_world_from_its_text_scene_has_none_of_the_content_of_a_layer`). Since issue #652 a game turns a layer on and off (REQ-SCENE-038), so "every layer on" of criterion 12 is tested: `req_scene_037_with_every_cell_and_every_layer_the_world_is_the_text_scene` in `crates/vibe-engine/tests/world_layers_text.rs` compares a world with two layers, and `req_scene_037_with_every_cell_loaded_the_world_is_the_text_scene` one without layers.

Issue #591 closed criterion 10, with REQ-SCENE-039: a cell has the state `Loading` while it is read and while its units are put into the running world, and `Worlds::is_ready(request)` requires an open world with no cells loading and no pending check after enabling a layer or requesting a retry. A failed cell is not waited for. The engine looks at the load points once in a frame, before the systems of the game, so a load point that a system moves counts from the next frame on.

**Opening.** The resource `Worlds` of `vibe-engine`: `open(path)` gives a `WorldRequest`, and `state(request)` a `WorldState`, which is `Waiting`, `Open` with the handle of the spawn of the always loaded part, `Failed` with the error, `Closing` or `Closed`. `close(request)` begins removal. The engine does these once in a frame, in the phase `Input`, after the requests for scenes (REQ-SCENE-025) and before the systems of the game. A world from a pack is `Waiting` while its always loaded part is read and put into the running world (REQ-SCENE-039). A world that cannot be opened is written to the log once, and nothing of it is in the running world.

**Load points.** The component `LoadPoint` marks an entity. Its place is that of its `Transform` when it has no parent, and that of its `GlobalTransform` under a parent, which is one frame old. A place that is not a finite number is no load point.

**Distances.** The resource `WorldLoadSettings` has `load_distance` (default 128, the default side of a cell) and `remove_margin` (default 16). The remove distance is the two together. A distance is measured on the ground, from the load point to the box around the content of the cell (REQ-SCENE-036), and is zero over the box. A cell of level *n* has the distances times 2ⁿ. The engine reads the settings in every frame.

**In each frame**, for each open world: the cells that are at the remove distance or farther from every load point begin removal, whether loaded or loading. The cells that are not loaded and nearer than the load distance are given to the thread that reads them, the nearest first. Cells at the same distance are in the order of the header.

**A cell** is one spawn, which `SceneSpawner::spawn_runtime_unit_reporting` of `vibe-scene` makes unit by unit. An entity of the cell without a parent in the cell is put under the entity that the map of ids has for its parent, which is of the always loaded part. Removing the cell uses `SceneSpawner::despawn_last_unit`: the entities of the spawn that are alive are removed, an entity of the game under one of them stays without a parent, and the entity above the cell no longer has the entities of the cell in its list of children. `Worlds::cells(request)` and `Worlds::cell(request, cell)` give a `CellState`: `NotLoaded`, `Loading`, `Loaded` with the handle of the spawn, `Removing` or `Failed` with the error. They are about the content of no layer. What a layer has in a cell is a spawn of its own, with a state of its own: `Worlds::layer_cells(request, layer)`.

**A failed cell** keeps its error until the world closes or the game clears that failure with `Worlds::retry_cell(request, cell, layer)` ([REQ-SCENE-052](REQ-SCENE-052.md)). Pass `None` for content outside layers. A successful request leaves the cell `NotLoaded` until the normal distance and layer rules call for it. See `req_scene_052_one_failure` and `req_scene_052_when_wanted` in `crates/vibe-engine/tests/world_retry.rs`.

**Without a pack**, `open(path)` reads the text scene at the path and spawns it whole but for the content of its layers, as a scene is loaded. The world has no cells then. A layer that is on is spawned whole from the text scene (REQ-SCENE-038).

**Two worlds** can be open at once. The same world cannot be open twice: the second request fails, because the ids are in the world.

**Limits.**

- The children of one always loaded entity that are in different cells are in the order in which their cells were loaded, not in the order of the text scene. The test of criterion 12 compares the children of an entity as a set, and everything else as REQ-SCENE-028 does.
- A setting of the scene (`AmbientLight`, `FogSettings`) is read from the always loaded part only. An entity that carries one and is in a cell gives no resource.
- A component of a cell that names an entity (`EntityRef`) is read with the entities that are in the running world then. It names an entity of the always loaded part, or of a cell that is loaded. One that names an entity of a cell that is not loaded is left out, with a warning. Since issue #604 a pack has no such component: the build step puts the two entities into one unit (REQ-SCENE-040).
- An entity of the always loaded part that the game removed takes the units under it with it. A cell with a unit under such an entity fails when it is loaded later.
- In each frame, every cell of the header is compared with every load point. Nothing looks the cells up by their place in the grid.
- `Game` has no world as its first scene: a startup system opens it.
- `Scenes::change_to` does not close a world.
- The times that were measured are in REQ-SCENE-039.

Tests: `crates/vibe-engine/tests/open_world.rs`, `crates/vibe-engine/tests/world_cells.rs` and, for the value of criterion 10, `crates/vibe-engine/tests/world_loading.rs`, with the world of `crates/vibe-engine/tests/town_pack/mod.rs`, and `crates/vibe-scene/tests/world_spawn.rs`.

## Notes

Frames go on while a cell is loaded: REQ-SCENE-039. A layer is turned on and off by REQ-SCENE-038.

"What the game changed is not kept" (criterion 9) is where a saved game over a world begins. That is later work and has no requirement yet.

How a load point is marked, and the names of the settings and of the request, are chosen in the pull request and listed there for the maintainer.

Whether two worlds can be open at once is left to the design. So is how `Game` is given a world as its first scene, and whether the always loaded part is then there before the first system runs (REQ-SCENE-008).

The load distance is measured to the box of the content. Whether a load point should also look ahead, by its speed, is not part of this requirement.
