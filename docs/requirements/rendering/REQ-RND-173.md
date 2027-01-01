# REQ-RND-173: The edge of a sun shadow is as wide as the sun makes it

| Field | Value |
|---|---|
| ID | REQ-RND-173 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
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

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_rnd_173_an_edge_is_as_wide_as_the_sun_makes_it` in `crates/vibe-engine/tests/render_features/sun_shadow_edge.rs`, on the GPU |
| 2 | `req_rnd_173_an_edge_is_sharp_where_the_thing_touches`, in the same file |
| 3 | `req_rnd_173_a_thing_near_the_ground_keeps_its_shadow_under_a_far_one`, in the same file |
| 4 | `req_rnd_173_low_has_the_edge_that_it_had`, in the same file, for the settings; the pictures with the tool of `scripts/same_pictures.sh` and the settings of Low for the sun, against the version before |
| 5 | `req_rnd_072_the_open_floor_does_not_shadow_itself_far_away` in `crates/vibe-engine/tests/render_features/sun_shadow_reach.rs`, on the GPU |
| 6 | `req_rnd_173_eight_real_frames_turn_the_reads_by_eight_angles` and `req_rnd_173_without_smoothing_over_time_the_reads_stay_and_are_twice_as_many` in `crates/vibe-engine/src/render/state/tests/sun_edge.rs`, on the GPU, from what the shaders got in 36 drawn frames; `req_rnd_173_the_turns_of_following_frames_are_spread_evenly` in `crates/vibe-renderer/src/csm/uniforms.rs`, for frames after hours; `req_rnd_173_frames_that_are_smoothed_turn_the_reads` in `crates/vibe-engine/tests/render_features/sun_shadow_edge/steps.rs`, on the GPU, for the picture |

What no criterion asks for is tested too. In `crates/vibe-engine/tests/render_features/sun_shadow_edge/`, on the GPU: `req_rnd_173_a_straight_edge_has_no_hard_line_beside_it` and `req_rnd_173_a_thin_wire_has_a_wide_faint_shadow` (`steps.rs`), `req_rnd_173_an_edge_beyond_the_border_of_a_map_is_as_wide_as_any`, `req_rnd_173_the_last_map_shades_to_its_end` and `req_rnd_173_the_view_of_the_maps_shows_where_a_map_ends` (`border.rs`). In `csm/uniforms.rs`: `req_rnd_173_the_reads_for_an_edge_have_a_limit` and `req_rnd_173_a_map_ends_where_its_widest_edge_still_fits`.

## Limits

- The map holds only the caster nearest to the sun. Where a crown hides a branch that is near the ground from the sun completely, the map knows only the crown: the shadow of the branch is as soft as that of the crown.
- Things at different distances that hide the sun from the same place give one width. Each counts by the share of the sun that a read stands for, so the nearest to the surface counts most.
- The search has few reads, and some of them miss what casts the shadow. In a picture without smoothing over time they miss it at the same place along the whole of a straight edge, and where one of them begins to find it the light has a step: a faint line beside the edge. The widest edges show it most. The table has the worst that was found in the part of the sun's light, under the straight edge of a slab 80 m above a floor, at every pixel of 2 mm, in the finest map, with the edge in as many directions as the table says. These are the largest that were found, and no bound.

| Level | Smoothing over time | Directions | Largest step between two pixels | Largest error |
|---|---|---:|---:|---:|
| Medium | No | 124 | 0.126 | 0.109 |
| High | No | 124 | 0.044 | 0.059 |
| Ultra | No | 28 | 0.053 | 0.047 |
| Medium | After 16 frames | 64 | 0.067 | 0.093 |
| High | After 16 frames | 28 | 0.035 | 0.026 |

- A thing thinner than its own edge is easily missed too. Under a wire of 1 cm, within 3 cm to each side and in three directions, the floor loses on High as much light as it should where the wire is 1 m above it (0.167 of the sun), and three quarters of that where it is 5 m above it (0.126 of 0.167).
- Near the border of a map a wide edge reads beyond it. So a map that has a next one ends earlier, by the widest edge that a place as deep below the camera as the map reaches can have, and by no more than a quarter of half its width. A place deeper than that, a map that reaches only a few metres or less, and the last map still miss what lies beyond their border.
- The edge is never narrower than 1.5 texels of the map to each side. In the far maps that is wider than what the sun makes from a near caster.
- The light in the air (REQ-RND-094) reads the maps with one read and has no such edge.
- Every directional light with shadows has the size of the sun. The moon is as large.
- The table of the maps that goes to the GPU is 16 bytes longer, for the number of reads and their turn. So each frame uploads 16 bytes more, on every level, and the first one 32, since its buffer is made with the table in it.
