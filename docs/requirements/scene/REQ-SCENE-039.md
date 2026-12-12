# REQ-SCENE-039: Loading a cell does not stop a frame

| Field | Value |
|---|---|
| ID | REQ-SCENE-039 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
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

## Notes

No limit in milliseconds is set here. ADR-0011 leaves the limits to these requirements, "from measurements of this engine", and there is no measurement of a world yet. The maintainer sets the limit when the first one is there.

The models and pictures that the entities of a cell name are loaded as for any entity (REQ-ASSET-009). A cell is loaded when its entities are in the world; their assets can still be loading. A game waits for them with the marks of REQ-ASSET-007.

Removing a cell is done in one frame. If the measurement shows that this is long, the budget has to cover it too, and this requirement changes.

Which threads do the work, those that read assets or others, is left to the design.

A target without threads, such as the web, is not set here. The study did not try it. There the same work has to be cut into pieces on the main thread.
