# REQ-SCENE-041: The memory of an open world depends on what is loaded

| Field | Value |
|---|---|
| ID | REQ-SCENE-041 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

The engine SHALL hold, for an open world, the header and the content that is loaded, and no data for an entity that is not loaded.

## Rationale

A text scene that is loaded leaves its whole document in the running world, as the resource `SceneDocument`. The study measured 2.6 kB for an entity with two small components: 2.6 GB for a million entities. Loading a part of a world saves little if the whole world is in memory in another form.

## Acceptance criteria

1. Loading a cell reads the entries of that cell from the pack, and no other entry.
2. The running world has no document of a world that was opened from a pack: the resource `SceneDocument` is not there for it.
3. After a cell is removed, the running world has no entity of it, and the map of ids has no entry of it.
4. After a cell is removed, the engine holds no bytes of it. A test loads and removes one cell a thousand times, and the memory in use after the last time is that after the first, counted by the allocator of the test program.
5. For the cells that are not loaded the engine holds the header (REQ-SCENE-036, criterion 6), and nothing else.
6. A pack that is a file is not read into memory: an entry is read from the file when it is asked for.

## Verification

Tests named `req_scene_041_*` in `vibe-engine`: a reader that counts what is read, by name, while a load point moves; the resources of the running world after a world is opened; a test program with an allocator that counts, for criterion 4; an inspection of the reader of a pack file for criterion 6.

A measurement, stated in this file when the requirement is built: the memory of the program for a world of 100 000 and of 1 000 000 entities with the cells around one load point loaded, and for the same scenes loaded whole from text.

## Notes

No limit of memory is set here, for the reason that REQ-SCENE-039 gives for the limit of a frame.

A pack that a game carries in memory (`scene_pack_bytes`, for the web) stays in memory whole, compressed. That is outside this requirement.

The models and pictures of a cell that was removed are removed by REQ-ASSET-010, after their wait.

A game that opens a world from its text scene, without a pack (REQ-SCENE-037, criterion 14), has the whole document in memory. This requirement is about a world from a pack.
