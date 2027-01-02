# REQ-RND-173: The edge of a sun shadow is as wide as the sun makes it

| Field | Value |
|---|---|
| ID | REQ-RND-173 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Issue #1332, from the shadows of overhead wires on snow; seen again under trees on a wet road |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The edge of a shadow of the sun SHALL be as wide as a sun of 0.533 degrees makes it, by the distance along the light between the surface and what casts the shadow, and no finer than the shadow map can show. A level of quality MAY keep an edge of one width.

## Rationale

The filter of the shadow maps had one width in texels, 3 × 3 reads. The shadow of a leaf 30 m along the light had the same edge as that of a stone on the ground. Where a texel of the map is large, the edge showed the steps of the map. On a wet road under a low sun, which mirrors the sun many times brighter than white, these steps read as paper cut-outs with a bright rim.

The width is not a setting. It follows from the size of the sun in the sky: 0.93 cm for each metre between the surface and the caster, measured across the light.

## Acceptance criteria

1. Under a sun straight above, on the High level, the floor below the straight edge of a slab 10 m and 40 m above it has the part of the sun's light that the open part of the sun's disc gives, within 0.08, at half a radius of the sun to each side of the middle of the edge and in the middle.
2. Where the slab lies on the floor, the floor 3 cm beside it has more than 0.98 of the light that it has without the slab.
3. Under the edge of a slab 0.1 m above the floor, the floor 3 cm inside its shadow is as dark with a second slab 30 m above the floor, whose edge is 5 cm further inside, as without it, within 0.02.
4. The Low level keeps the edge of one width that it had, and its pictures stay the same to the byte. So do those of any settings with `edge_taps` 0.
5. An open flat floor does not shadow itself (REQ-RND-072, criterion 5).
6. Where frames are smoothed over time, the reads of eight frames that follow each other are turned by eight angles with no gap of a quarter of a turn or more between them, however many frames went before. Without that smoothing they are the same for every pixel.
7. Level water with a wind (REQ-RND-164) shows the edge of criterion 1: what the sun adds to its own colour under the edge of a slab 40 m above it is, within 0.08, the part that the open part of the sun's disc gives.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_rnd_173_an_edge_is_as_wide_as_the_sun_makes_it` in `crates/vibe-engine/tests/render_features/sun_shadow_edge.rs`, on the GPU |
| 2 | `req_rnd_173_an_edge_is_sharp_where_the_thing_touches`, in the same file |
| 3 | `req_rnd_173_a_thing_near_the_ground_keeps_its_shadow_under_a_far_one`, in the same file |
| 4 | `req_rnd_173_low_has_the_edge_that_it_had`, in the same file, for the settings; the pictures with `scripts/same_pictures.sh` |
| 5 | `req_rnd_072_the_open_floor_does_not_shadow_itself_far_away` in `crates/vibe-engine/tests/render_features/sun_shadow_reach.rs`, on the GPU |
| 6 | `req_rnd_173_the_turns_of_following_frames_are_spread_evenly` and `req_rnd_173_without_smoothing_over_time_all_reads_lie_the_same` in `crates/vibe-renderer/src/pass/shadow_pass.rs` |
| 7 | `req_rnd_173_level_water_with_a_wind_has_the_same_edge` in `crates/vibe-engine/tests/render_features/sun_shadow_edge.rs`, on the GPU |

## Limits

- The map holds only the caster nearest to the sun. Where a crown hides a branch that is near the ground from the sun completely, the map knows only the crown: the shadow of the branch is as soft as that of the crown.
- Things at different distances that hide the sun from the same place give one width. Each counts by the share of the sun that a read stands for, so the nearest to the surface counts most.
- The search has few reads. The part of the light in an edge is within 0.09 of the right one with the reads of High and within 0.25 with those of Medium, for one straight edge in any direction, 2 m to 80 m away, by calculation.
- The edge is never narrower than 1.5 texels of the map to each side. In the far maps that is wider than what the sun makes from a near caster.
- The light in the air (REQ-RND-094) reads the maps with one read and has no such edge.
- Every directional light with shadows has the size of the sun. The moon is as large.
- The table of the maps that goes to the GPU is 16 bytes longer, for the number of reads and their turn. So each frame uploads 16 bytes more, on every level, and the first one 32, since its buffer is made with the table in it.
