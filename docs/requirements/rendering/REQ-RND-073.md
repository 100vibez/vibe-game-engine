# REQ-RND-073: A volume of probes gives a room in a large scene probes closer together than the scene's grid, blended into the grid at its border

| Field | Value |
|---|---|
| ID | REQ-RND-073 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #893, found in #854 (pull request #891); issue #1004; REQ-RND-020; `docs/decisions/ADR-0119-volumes-of-probes.md` |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

With `indirect_light` set to `IndirectLight::Probes`, a `ProbeVolume` SHALL give the surfaces inside its box their indirect light from probes as far apart as its spacing asks, and SHALL fade into the light of the scene's grid over one of its spacings outside its box.

## Rationale

The scene's grid spreads at most 4096 probes over the whole scene. A room inside a large scene gets the spacing of the scene: the demo's Room stands on a street 40 m long, and its probes are 2.18 m apart. Two faults followed (#854):

- **Daylight through the window filled one cell.** The light on the floor and the walls near the window was a soft patch the size of a cell, instead of a light that falls off from the window.
- **A thin slab leaked the sky at its edges.** A ceiling 20 cm thick under the open sky let about 1 % of the weight of the probes above it through along the cornice. Under a sky far brighter than the room, that showed as bright wedges in each cell. Pull request #891 hid them with an attic over the Room.

Walls much thinner than the spacing are a documented limit of probes. The published answer is a denser volume of probes for the room, blended into the coarse grid at its border (Majercik et al. 2021, section 7.3).

## Acceptance criteria

1. A volume has probes from one spacing below its box to at least one spacing above it, at its spacing. A spacing outside 0.25 m to 2.5 m is clamped to that range. A volume that would need more than 4096 probes gets a larger spacing.
2. Where volumes overlap, the densest counts first, then the smallest. The grid takes what the volumes leave.
3. A volume counts fully in its box, including the faces of the box. Outside the box its weight falls linearly to 0 over one of its spacings on each axis, and the weights of the axes multiply. An open floor under an even sky, half of it inside a volume, keeps the light of the sky alone within 3 % along a line across the border, with no step between points 0.25 m apart larger than 0.2 % of it.
4. At most 8 volumes and 4096 of their probes are read: the volumes nearest the camera. After a change of the scene, the probes of the volumes are measured first, nearest the camera first. A camera that moves keeps the volumes' probes while the same volumes are taken.
5. Take a room under an even sky in a scene whose grid has its probes about 2 m apart. The room has a window 2 m wide in a wall 30 cm thick, and walls and a ceiling of albedo 0.02. With a volume 0.75 m apart around the inside of the room, the floor in front of the window differs from the calculated light of the sky through the window by at most 25 % on average, over eight points from 0.5 m to 6 m from the wall. From 1 m on, its light falls with every step away from the window.
6. Take a closed room under an even sky, with a ceiling 20 cm thick and nothing above it, in the same scene. With the volume, the cornice and the ceiling get at most 10⁻⁴ of the light of the sky.
7. A scene without a volume draws the pictures that it drew before, with the surface shader of before: its surfaces read no volume.
8. The probes of a volume take 5.6 KB each, and the buffers grow in steps of 1024 probes.
9. With the demo Room's volume, at 2560 × 1440 on an Apple M5, a frame at rest takes at most 0.5 ms longer than without it, and so does a frame while the camera orbits the room. The frames are measured whole by the clock, with two renderers of the same view drawing frame by frame in turn.

## Verification

| Criterion | Test |
|---|---|
| 1 | Unit tests `a_volume_has_probes_one_spacing_beyond_its_box` and `a_volume_that_needs_too_many_probes_gets_a_larger_spacing` in `crates/vibe-renderer/src/gi/volumes/tests.rs` |
| 2 | Unit test `volumes_are_read_densest_first_then_smallest` in the same file |
| 3 | GPU unit test `a_volume_counts_fully_in_its_box_and_fades_over_one_spacing_outside` in `crates/vibe-renderer/src/gi/volumes/gpu_tests.rs`. Picture test `req_rnd_073_an_open_floor_has_no_seam_where_a_volume_meets_the_grid` in `crates/vibe-engine/tests/render_features/probe_volumes.rs` |
| 4 | Unit tests `the_volumes_nearest_the_camera_are_measured_first_and_kept_within_the_budget`, `at_most_eight_volumes_are_read` and `a_camera_that_moves_keeps_the_layout_while_the_same_volumes_are_taken` in `crates/vibe-renderer/src/gi/volumes/tests.rs` |
| 5 | Picture test `req_rnd_073_the_light_of_a_window_falls_off_from_the_window` in `crates/vibe-engine/tests/render_features/probe_volumes.rs`, on the GPU |
| 6 | Picture test `req_rnd_073_no_sky_leaks_at_the_cornice_of_a_thin_ceiling` in the same file, on the GPU |
| 7 | `scripts/same_pictures.sh`, every byte equal. The version of the surface shader is chosen in `crates/vibe-renderer/src/pipeline_builder/features.rs`; `crates/vibe-renderer/src/pbr/surface_shader.rs` tests that every version is valid and binds what it reads |
| 8 | By inspection of `ProbeResources` in `crates/vibe-renderer/src/gi/probes.rs` |
| 9 | Measured by hand, as ADR-0119 describes: −0.42 to −0.29 ms at rest from the front and from the window corner, −0.57 to −0.33 ms while orbiting |

Criteria 5 and 6 are measured against the scene's grid alone, so that each test also shows that it can see the fault. On an Apple M5, the floor in front of the window differs by 18.5 % on average with the volume and by 43.3 % with the grid alone. Near the window, the grid alone lights the floor 2.3 times as bright as calculated. The cornice gets at most 5 × 10⁻⁵ of the sky with the volume, and 1.4 × 10⁻³ to 2.2 × 10⁻³ with the grid alone.

## Notes

**Cost (issue #1004).** With the probes read in the surface shader, the Room with its volume took 1.7 to 2.7 ms longer per frame. A read with a cage chosen at run time, or a kernel that can read either a volume or the grid, takes about 1.4 ms more at 2560 × 1440, also for pixels that only read the grid.

For deferred lighting, a pass `volume_light` now does the reading:
- three kernels, each with one known cage;
- at every second pixel in each direction, then brought to each pixel with weights for its plane and its normal.

The deferred lighting reads the result with one load, and a frame of the Room is 0.3 to 0.6 ms faster with the volume than without it.

The rest of the difference at the window is that of every probe: a probe measures the light where it stands, 0.25 m to 0.75 m above the floor. Near the window it sees more of the window than the floor does. A volume half as far apart (0.5 m) does not change it (18.0 %).
