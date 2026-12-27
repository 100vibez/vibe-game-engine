# REQ-RND-066: The probe grid of a large scene covers the ground that the view shows, also from high above and from an orthographic camera far back

| Field | Value |
|---|---|
| ID | REQ-RND-066 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #838, found in #835 (pull request #837); REQ-RND-020; `docs/decisions/ADR-0100-a-probe-grid-follows-the-view-into-the-scene.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

With `indirect_light` set to `IndirectLight::Probes`, the grid of probes of a scene that is too large for one grid SHALL cover the place where the view meets the scene, for a camera in the scene, a camera high above it and an orthographic camera at any distance behind what it shows, and SHALL stay around a camera in the scene whichever way that camera turns.

## Rationale

A scene that needs more than 4096 probes 2.5 m apart gets a grid of 22 × 8 × 22 probes that moves with the view: 52.5 m wide and 17.5 m high. It was centred on the position of the camera. A new scene of the editor has a floor 2000 m wide (#823); a camera 15 m or more above it left the floor below the lowest layer of probes, and the floor had only the light of the sky, as if nothing stood on it. An orthographic camera stands behind what it shows, 20 m more than its distance in the editor (REQ-EDITOR-144), and put the grid at its own position, as the sun's cascades did before REQ-RND-006, criterion 5.

Every move of that grid also started a new epoch of measuring, in which every probe counts only 4 of its earlier measurements: moving the camera across the border of a cell made the light of all probes noisy again.

## Acceptance criteria

1. A camera in the scene has the grid around itself, the same grid whichever way it looks, with at least 2 cells between itself and the border of the grid on each axis when the scene allows.
2. Above a floor 2000 m wide with a pillar 6 m high, a camera 15 m, 60 m or 500 m above the floor looking straight down has the floor below it inside the grid, at least one cell from its border; a camera 40 m to 300 m up and 20 m to 150 m back, looking at a point of the floor, has that point inside the grid, at least one cell from its border.
3. An orthographic camera looking down has the same grid 20 m and 150 m above what it shows; an orthographic camera has the place where its view meets the scene inside the grid, at least one cell from its border.
4. The grid moves only when the place that the view asks for is more than one cell from it on an axis. After a move, the probes that stay in the grid keep what they measured: the epoch of the measurements does not change.
5. On the floor of a new scene of the editor (a slab of 2000 × 0.1 × 2000 m, top at 0, albedo 0.3) with a pillar of 4 × 6 × 4 m, under the sun and the sky, seen straight down, the light of 1 m² of floor in the shade of the pillar is the one seen from 8 m above within 5 %, and that of 1 m² in the sun within 2 %, from 15 m and 60 m in perspective and from an orthographic camera 150 m above; and in the shade, it differs from the light of the sky alone by more than 10 % in each view.
6. Between two directions of the view a quarter of a degree apart, the grid does not move at all for a camera in the scene, also in a scene higher than the grid. For a camera 20 m above a flat scene it moves by less than 6 m.

## Verification

| Criterion | Test |
|---|---|
| 1 | `a_camera_in_the_scene_has_the_grid_around_it_whichever_way_it_turns` in `crates/vibe-renderer/src/gi/follow.rs` |
| 2 | `the_ground_below_a_high_camera_is_inside_the_grid`, `the_ground_that_a_high_view_looks_at_is_inside_the_grid` in `follow.rs` |
| 3 | `an_orthographic_view_far_back_has_the_grid_of_one_near` in `follow.rs`; inspection: `view_line` in `crates/vibe-renderer/src/pass/indirect_light_pass.rs` begins the line of an orthographic camera at `cascade_center` |
| 4 | `the_grid_moves_only_when_the_view_is_more_than_a_cell_away` in `follow.rs`, `after_a_move_only_the_new_cells_begin_anew` in `crates/vibe-renderer/src/gi/grid.rs` |
| 5 | Picture test `req_rnd_066_the_floor_below_a_high_view_has_the_light_of_the_probes` in `crates/vibe-engine/tests/render_features/probe_grid.rs`, on the GPU |
| 1, 6 | `a_turn_past_the_horizon_does_not_throw_the_grid_ahead` in `follow.rs`; picture tests `req_rnd_109_a_turn_past_the_horizon_has_no_step` and `req_rnd_066_a_turn_past_the_horizon_leaves_the_light_of_the_walls` in `light_around_air.rs`, on the GPU |

Before the change, the picture test of criterion 5 fails on an Apple M5: from 15 m above, the shade measures 0.0379, the light of the sky alone, against 0.0326 from 8 m.

## Notes

Since criterion 6, some views no longer have the grid where they look:

- A camera outside the scene that looks down less steeply than about 15 degrees. The grid is short of the place it looks at, and with a look half as steep it is at the camera.
- A camera in a low scene, more than 3.75 m above its lowest point, that looks down, as in a low overview of the editor. The grid is around the camera (criterion 1).

The grid is 52.5 m wide. An overview from high up at a slant shows more ground than that; the ground outside the grid has the light of the sky alone. Cascades of coarser grids would cover it (ADR-0100, option 4).
