# REQ-SCENE-041: The memory of an open world depends on what is loaded

| Field | Value |
|---|---|
| ID | REQ-SCENE-041 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md`; built in issue #614 |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

The engine SHALL hold, for an open world, the header and the content that is loaded, and no data for an entity that is not loaded.

## Rationale

A text scene that is loaded leaves its whole document in the running world, as the resource `SceneDocument`. The study measured 2.6 kB for an entity with two small components: 2.6 GB for a million entities. Loading a part of a world saves little if the whole world is in memory in another form.

## Acceptance criteria

1. Loading a cell reads the entries of that cell from the pack, and no other entry.
2. The running world has no document of a world that was opened from a pack: the resource `SceneDocument` is not there for it.
3. After a cell is removed, the running world has no entity of it, and the map of ids has no entry of it.
4. After a cell is removed, the engine holds no data of it, and the memory in use does not grow with the number of cells that were loaded and removed. A test loads and removes one cell a thousand times: the memory in use after the last time is that after the hundredth, to within 4 kB, counted by the allocator of the test program. The storage that the running world took for the cell stays with the running world, for the next cell.
5. For the cells that are not loaded the engine holds the header (REQ-SCENE-036, criterion 6) and the index of the pack, and nothing that depends on what is in them.
6. A pack that is a file is not read into memory: an entry is read from the file when it is asked for.

## Verification

Tests named `req_scene_041_*` in `crates/vibe-engine/tests/world_memory/`, a test program with an allocator that counts the bytes in use:

| Criterion | Test |
|---|---|
| 1 | `req_scene_041_loading_a_cell_reads_its_entry_and_no_other`: a reader that notes each name, while a load point moves |
| 2 | `req_scene_041_a_world_from_a_pack_leaves_no_document` |
| 3 | `req_scene_041_a_removed_cell_leaves_no_entity_and_no_id` |
| 4 | `req_scene_041_a_cell_that_is_loaded_and_removed_a_thousand_times_takes_no_more_each_time` |
| 5 | `req_scene_041_cells_that_are_not_loaded_cost_no_more_for_what_is_in_them`: two packs of the same cells, one about 400 times larger, give the same bytes in use, to within 1 kB |
| 6 | `req_scene_041_a_pack_file_is_not_read_into_memory`: the most bytes in use are less than half the pack file |

Criterion 6 is also read from the code: `AssetReader::of_pack_files` in `crates/vibe-assets/src/pack_read.rs` keeps the file open and reads one chunk at its place for each entry.

The measurement is two ignored tests of the same program, `req_scene_041_measurement_*`.

### As built (issue #614)

**What was there.** Criteria 1, 2, 3, 5 and 6 held when the tests were written: the pack, the worlds of REQ-SCENE-037 and the removal of a spawn (REQ-SCENE-023) were built that way. No test said so.

**What was found.** The first test of criterion 4 failed: each load and removal of a cell with 45 entities left about 11 kB in use. The cause was in the core: nothing dropped the records of removed components. It was fixed under its own issue (#616, criterion 9 of [REQ-CORE-009](../core/REQ-CORE-009.md)), and the test of criterion 4 fails without that fix.

**Criterion 4 was changed.** It first said that the memory after the last time is that after the first. That does not hold, and not because of a leak: the memory grows in the first times and then stays. The growth was not traced to each list of the engine. Two causes fit the numbers: the two lists of removal records are filled in the first two rounds and keep their room, and a hash table grows once when its emptied places are used up. Measured for a cell of 45 entities that takes 58 kB while it is loaded, as bytes in use more than before the first load:

| After removal number | 1 | 2 | 100 | 1000 |
|---|---|---|---|---|
| Bytes | 68 331 | 79 083 | 80 683 | 80 683 |

**The memory does not fall when a cell is removed.** The data of the cell is dropped: its entities, their components and its entries in the map of ids. The memory in use is not less after the removal than with the cell loaded: the ECS library keeps the room of its tables, and the next cell uses it. So the memory in use follows the most content that was loaded at one time, and not the content that is loaded now. The test of criterion 4 checks that what stays is less than two loaded cells take.

**Criterion 5 was changed.** It first said the header, and nothing else. The reader of the pack also holds the index of the pack. Measured: about 120 bytes for a cell in the header with its state, and about 150 bytes for its entry in the index, whatever is in the cell.

**A game that removes entities needs its fixed step.** The records of removals are dropped when the fixed step has run (REQ-CORE-009, criterion 9). The tests give every frame a length in which it runs once.

### Measured

The field of the measurement of REQ-SCENE-039, with five entities for each unit of content and the same number of entities for each unit of ground in both sizes. The grid and the distances of loading are the default ones, and one load point is in the middle. The game has no window and no renderer. Bytes in use, counted by the allocator, on 2026-12-13:

| | 100 000 entities | 1 000 000 entities |
|---|---|---|
| Cells with content | 676 | 6 400 |
| The text scene, as a file | 52.1 MB | 520.8 MB |
| The pack, as a file | 0.91 MB | 9.76 MB |
| From the pack: the game before the world, with the index of the pack | 0.23 MB | 1.08 MB |
| From the pack: the world open, no cell loaded | 0.45 MB | 1.98 MB |
| From the pack: the cells around the load point loaded | 1.13 MB (7 cells, 1 095 entities) | 2.57 MB (5 cells, 805 entities) |
| From the pack: the most at any time | 1.22 MB | 2.78 MB |
| From the text scene: the whole world loaded | 333 MB | 3 009 MB |
| From the text scene: the most at any time | 343 MB | 3 149 MB |
| The build of the pack: the most at any time | 0.82 GB | 8.15 GB |

A world from its text scene takes 3.0 to 3.3 kB for an entity. The study measured 2.6 kB for the document alone. A loaded entity of a cell takes 0.6 to 1.3 kB, in a game without a renderer.

The build step is the large one: it had 8.1 to 8.2 kB in use for an entity at the most, with the text scene that it reads. No requirement sets a limit for it.

**Not measured:** a game with a window and a renderer, where the meshes and materials of a cell are assets (REQ-ASSET-010); a load point that crosses the world; a world of a real game; the web.

## Notes

No limit of memory is set here, for the reason that REQ-SCENE-039 gives for the limit of a frame.

A pack that a game carries in memory (`scene_pack_bytes`, for the web) stays in memory whole, compressed. That is outside this requirement.

The models and pictures of a cell that was removed are removed by REQ-ASSET-010, after their wait.

A game that opens a world from its text scene, without a pack (REQ-SCENE-037, criterion 14), has the whole document in memory. This requirement is about a world from a pack.
