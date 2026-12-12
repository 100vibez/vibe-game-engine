# REQ-SCENE-037: A game loads the cells near its load points and removes the others

| Field | Value |
|---|---|
| ID | REQ-SCENE-037 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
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
4. A wanted cell is loaded: its units are spawned.
5. A loaded cell stays until no load point is nearer to it than the remove distance. The remove distance is larger than the load distance, by a setting. So a load point that moves to and fro over a border does not load and remove a cell each time.
6. With no load point, only the always loaded part is in the running world.
7. Of two wanted cells, the one that is nearer to a load point is loaded first.
8. The entities of a loaded cell are one spawn (REQ-SCENE-023): they carry its handle and are in the map of ids. Removing a cell removes its entities that are still alive, wherever they are then. An entity that the game made in code stays.
9. A cell that is loaded a second time is as the build made it. What the game changed in it is not kept.
10. A system reads the state of each cell: not loaded, loading, loaded, or failed with the error. It also reads one value that says whether every wanted cell is loaded, so that a game can wait before it shows a place.
11. A cell that cannot be read, or whose bytes are not valid, is failed and written to the log once. The world stays open and the other cells are loaded.
12. With every cell loaded and every layer on, the running world has the entities and the components of the text scene that is spawned whole. A test compares the two as REQ-SCENE-028 does.
13. Closing a world removes its always loaded part and every loaded cell.
14. A game that has no pack opens the world from its text scene. The whole scene is spawned, without the units of layers that are off, and load points have no effect. So a game runs during development without a build (ADR-0011, line 1).

## Verification

Tests named `req_scene_037_*` in `vibe-engine`, with a `vibe_core::App`, no window, and a world of some cells on two levels: a load point that is moved in steps across the world, with the set of loaded cells after each step; two load points; none; a point that goes to and fro over a border; an entity that the game moved out of its cell and one that it made in code, when the cell is removed; a cell with damaged bytes; every cell loaded, compared with the text scene; the same game with and without a pack.

## Notes

Frames go on while a cell is loaded: REQ-SCENE-039. A layer is turned on and off by REQ-SCENE-038.

"What the game changed is not kept" (criterion 9) is where a saved game over a world begins. That is later work and has no requirement yet.

How a load point is marked, and the names of the settings and of the request, are chosen in the pull request and listed there for the maintainer.

Whether two worlds can be open at once is left to the design. So is how `Game` is given a world as its first scene, and whether the always loaded part is then there before the first system runs (REQ-SCENE-008).

The load distance is measured to the box of the content. Whether a load point should also look ahead, by its speed, is not part of this requirement.
