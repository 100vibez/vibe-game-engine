# REQ-SCENE-038: A game turns a named layer of a world on and off

| Field | Value |
|---|---|
| ID | REQ-SCENE-038 |
| Area | Scene |
| Priority | Low |
| Status | Verified |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

A system of a game SHALL be able to turn a layer of an open world on and off, and the content of a layer SHALL be in the running world only while the layer is on.

## Rationale

Some content of a world depends on what happened in the game: the bridge that is whole until the story breaks it. The distance to a load point says nothing about it. Without layers a game has to make such content in code, or to keep it in scenes of its own and to place and load them by hand.

## Acceptance criteria

1. A layer is off when a world is opened, unless the request that opens the world names it as on.
2. While a layer is off, no unit of it is in the running world, near a load point or not, and no entry of it is read from the pack.
3. Turning a layer on loads its units in the cells that are wanted, as other content of a cell is loaded (REQ-SCENE-037, REQ-SCENE-039). From then on its content is loaded and removed with the cells.
4. Turning a layer off removes its units from the running world before the systems of the next frame run. Other content of the same cells stays.
5. A system reads whether a layer is on, and whether its content in the wanted cells is loaded.
6. A name that the world does not have is an error that the caller gets as a value. Nothing changes.
7. Turning a layer on that is on, or off that is off, changes nothing.

## Verification

Tests named `req_scene_038_*` in `vibe-engine`: a world with two layers that have content in the same cells as content of no layer; a reader that counts what is read, by name, while a layer is off; a layer turned on near a load point and far from it; a layer turned off; a layer that is on from the start; a name that is not there.

| Criterion | Test |
|---|---|
| 1 | `req_scene_038_a_layer_is_off_until_a_system_turns_it_on`, `req_scene_038_a_layer_that_the_request_names_is_on_from_the_start` |
| 2 | `req_scene_038_a_layer_is_off_until_a_system_turns_it_on`, `req_scene_038_a_layer_that_is_turned_off_is_gone_before_the_next_systems`, `req_scene_038_a_layer_that_is_turned_off_while_it_loads_never_appears` |
| 3 | `req_scene_038_a_layer_is_off_until_a_system_turns_it_on` |
| 4 | `req_scene_038_a_layer_that_is_turned_off_is_gone_before_the_next_systems`, `req_scene_038_a_layer_that_is_turned_off_while_it_loads_never_appears` |
| 5 | `req_scene_038_a_layer_is_off_until_a_system_turns_it_on`, `req_scene_038_a_layer_is_loading_while_its_content_is_read`, and the states that the other tests read |
| 6 | `req_scene_038_a_name_that_the_world_does_not_have_is_an_error`, `req_scene_038_a_world_that_is_not_open_yet_has_no_layer_to_turn_on`, `req_scene_038_a_text_scene_without_the_layer_of_the_request_is_not_opened` |
| 7 | `req_scene_038_turning_a_layer_to_what_it_is_changes_nothing` |

For a game without a pack (REQ-SCENE-037, criterion 14): `req_scene_038_a_world_from_its_text_scene_turns_its_layers_on_and_off` in `vibe-engine`, and in `vibe-scene` `req_scene_038_the_layers_of_a_text_scene_are_named`, `req_scene_038_a_layer_of_a_text_scene_is_spawned_as_a_spawn_of_its_own` and `req_scene_038_in_a_text_scene_the_nearest_mark_names_the_layer`.

## Notes

Priority is Low because a world works without layers: REQ-SCENE-035 and this requirement can come after the others of step 3.

A change from one layer to another in which no frame shows both or neither is not part of this requirement. The content of the new layer takes frames to load. A game turns the new layer on, waits for the state of criterion 5, and then turns the old one off, behind a picture if the frames in between must not be seen.

Which layers are on is state of the running game. Keeping it in a saved game is later work.

### As built (issue #652)

Every criterion. The layers of a world are those of REQ-SCENE-035: the build step puts the content of each layer into parts of cells of its own, and the header of the world names the layers (REQ-SCENE-036).

**A system names a layer by its text**, through the resource `Worlds` of `vibe-engine`:

| Call | What it does |
|---|---|
| `open_with_layers(path, names)` | Asks for a world as `open(path)` does, with these layers on from the start (criterion 1) |
| `turn_layer_on(request, name)` | Turns a layer of an open world on (criterion 3) |
| `turn_layer_off(request, name)` | Turns it off (criterion 4) |
| `layer(request, name)` | Gives the `LayerState` of the layer (criterion 5) |
| `layer_cells(request, name)` | Gives each cell that has content of the layer, with the `CellState` of that content |

The three calls in the middle give a `Result`. The error is `SceneError::NoSuchLayer`, with the name of the world and the name that was given, for a layer that the world does not have, and `SceneError::WorldNotOpen` when the state of the request is not `WorldState::Open`. Nothing changes then (criterion 6). A request to open a world that names a layer that the world does not have fails: its state is `WorldState::Failed` with `NoSuchLayer`, and nothing of the world is in the running world.

**`LayerState`** is `Off`, `Loading` or `Loaded`. A layer that a system turned on is `Loading` at once, and `Loaded` when the engine has looked at it and none of its cells is loading. A failed cell is not waited for, as in `Worlds::is_ready`. `is_ready` is also false until the engine has looked at a layer that was turned on, so a game that turns a layer on and waits for the world to be ready sees the content.

**The engine comes to the layers once in a frame**, in the phase `Input`, with the cells (REQ-SCENE-037), before the systems of the game:

- A cell with content of a layer that is on is treated as a cell with content of no layer: it is loaded when a load point is nearer than the load distance to the box around that content, read on the thread, put into the running world within the budget (REQ-SCENE-039), and removed outside the remove distance. It is a spawn of its own, with its own state.
- A cell with content of a layer that is off is taken out: content that is loaded is removed, and content that is on its way never appears. So the content of a layer that a system turned off is gone when the systems of the next frame run. The cell of the same place with content of no layer, or of another layer, is another spawn and stays.
- No entry of a layer that is off is asked for. A read that was asked for while the layer was on can still finish; what it read is dropped.

Turning a layer to what it is changes nothing: the state stays `Loaded`, and nothing is read (criterion 7). A layer that is turned off and on again between two frames keeps its content.

**A game without a pack** opens the world from its text scene, without the content of its layers (`SceneSpawner::spawn_without_layers_reporting`). The names of the layers are those that the marks of the scene name (`SceneSpawner::layers_of`). The engine keeps the text scene of a world that has layers. A layer that is on is spawned whole, as a spawn of its own, in the frame in which the engine comes to it (`SceneSpawner::spawn_layer_reporting`), and a layer that is off is removed in that frame. Load points have no effect, and `layer_cells` is empty.

For a packed world, `Worlds::retry_cell(request, cell, Some(name))` clears one failure in the named layer ([REQ-SCENE-052](REQ-SCENE-052.md)). Until the next cell check the world is not ready and that layer reports `Loading` if enabled or `Off` otherwise. See `req_scene_052_only_the_named_content` and `req_scene_052_off_layer` in `crates/vibe-engine/tests/world_retry.rs`.

**Limits.**

- Turning a layer off and on does not clear a failed cell. A failed layer of a text scene cannot be retried while the world is open. Its `LayerState` is `Loaded`: nothing of it is on its way.
- A world that is opened from its text scene expands the instances of the scene again each time a layer is spawned. The scene is in memory while the world is open. This is for development: a game that is shipped has a pack.
- A text scene is not checked as the build checks a world (REQ-SCENE-035, "Limits"). A mark of a layer under a mark of another layer gives the entity to the layer of the nearest mark, and that layer cannot be spawned while the layer over it is off.
- In each frame every cell of the header is looked at, also the cells of layers that are off.
- Which layers are on is not kept when a world is closed and opened again.

**Not tried.** A game with a window. A world of a real game. Many layers, or a layer with many cells: no time was measured.

Tests: `crates/vibe-engine/tests/world_layers_on.rs` for a game with a pack and `crates/vibe-engine/tests/world_layers_text.rs` for one without, with the world of `crates/vibe-engine/tests/town_pack/harbour.rs`, and `crates/vibe-scene/tests/world_marks/layers_written.rs`.
