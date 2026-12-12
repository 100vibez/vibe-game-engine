# REQ-SCENE-038: A game turns a named layer of a world on and off

| Field | Value |
|---|---|
| ID | REQ-SCENE-038 |
| Area | Scene |
| Priority | Low |
| Status | Proposed |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-engine` |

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

## Notes

Priority is Low because a world works without layers: REQ-SCENE-035 and this requirement can come after the others of step 3.

A change from one layer to another in which no frame shows both or neither is not part of this requirement. The content of the new layer takes frames to load. A game turns the new layer on, waits for the state of criterion 5, and then turns the old one off, behind a picture if the frames in between must not be seen.

Which layers are on is state of the running game. Keeping it in a saved game is later work.
