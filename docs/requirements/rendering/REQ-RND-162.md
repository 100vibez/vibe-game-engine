# REQ-RND-162: The ground has a level for each kind of hardware

| Field | Value |
|---|---|
| ID | REQ-RND-162 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1620 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-editor` |

## Requirement

How finely the ground of [REQ-RND-161](REQ-RND-161.md) is drawn SHALL be a setting of the project with the levels of every other setting: Off, Low, Medium, High and Ultra. Every level SHALL draw the same ground from the same files without a gap, and a lower level SHALL draw fewer triangles than the one above it. The lowest SHALL need nothing that the core of WebGPU does not have.

## Rationale

The engine is not for strong cards alone: every part of the frame has levels that the hardware chooses between, and the lowest is written with the GPU of a phone in mind. The ground is drawn as pieces of one count of cells ([ADR-0230](../../decisions/ADR-0230-ground-from-a-grid-of-heights.md)), so the count of cells is the level: posts twice as far apart at the same distance are a quarter of the triangles.

## Acceptance criteria

1. `RenderChoices::terrain` is a `Quality`, `High` where a file says nothing. A piece has 16 cells along a side at `Low`, 32 at `Medium` and 64 at `High` and `Ultra`; the finest posts reach as far as is needed for no gap (a little over two sides of a piece), and at `Ultra` three sides. `Off` gives `RenderConfig::terrain` nothing.
2. At every level, with tiles of 128 cells, every place of the ground is in exactly one piece and two pieces that meet have one border, as in criteria 1 and 2 of [REQ-RND-161](REQ-RND-161.md); and each level draws fewer triangles than the one above it, the lowest an eighth of `High` or less on the ground of the test.
3. In the picture every level draws the ground without a gap over the end of the finest posts.
4. With `Off` no ground is drawn, and its maps are not kept on the GPU.
5. The project settings of the editor have the setting, under Pipeline.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_162_each_level_of_the_ground_has_its_cells_and_its_reach` in `crates/vibe-renderer/src/render_choices/tests.rs` |
| 2 | `req_rnd_162_every_level_covers_the_ground_once_and_its_pieces_have_one_border` in `crates/vibe-renderer/src/terrain/tests.rs`; that a frame draws fewer triangles at each level than at the one above it, with tiles of 128 cells and the level changed while the renderer runs: `req_rnd_162_each_level_draws_its_own_triangles_and_off_frees_the_maps` in `crates/vibe-engine/tests/render_features/terrain/levels.rs` |
| 3 | `req_rnd_162_every_level_draws_the_ground_without_a_gap_and_off_draws_none` in `crates/vibe-engine/tests/render_features/terrain/levels.rs`. The tiles of that test have 16 cells, and a piece is never wider than half a tile, so every level draws pieces of 8 cells there: the picture proves that the setting reaches the frame, and criterion 2 proves the pieces of each level. `req_rnd_162_each_level_draws_its_own_triangles_and_off_frees_the_maps`, the same file, has tiles of 128 cells: no gap at any level over the end of the finest posts, and each level with its own count of triangles |
| 4 | The same two tests, for what is drawn. The second also reads the memory that the renderer counts for the maps: none with `Off`, and the same as before when the level comes back. That the GPU has freed it is not tested |
| 5 | Not tested: the row is in `crates/vibe-editor/src/shell/project_settings/table.rs` |

## Notes

Not met, and stated:

- A fixed mesh for each tile with skirts, which the plan of this work named as the form for phones, is not built. `Low` is the same pieces at 16 cells, in the same shader. Whether a phone needs less is not known: none was measured.
- The heights, the far colour and the road are on the GPU at every level in full: the level changes the triangles, not the memory.
- The shadow maps of the sun draw the ground at the level of the picture.
