# REQ-RND-061: Reflection probes cost nothing without a probe, and stay within limits of time and memory with one

| Field | Value |
|---|---|
| ID | REQ-RND-061 |
| Area | Rendering |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #763; `docs/decisions/ADR-0095-reflection-probes.md`; ADR-0007 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A scene without a reflection probe SHALL be drawn as before, and a scene with probes SHALL stay within the limits of time and memory below.

## Rationale

ADR-0007: the limits are set before the code. Lagarde (2012) reports 128 texels per side for glossy reflections, and a cost per pixel that grows with each cube map read. The issue asks that no frame gets long while a probe is drawn.

## Acceptance criteria

1. Without a probe, `scripts/same_pictures.sh` finds every byte equal, and the frame has no pass for probes.
2. A probe takes at most 1.1 MB of the GPU; the pass at most 1.2 MB more for capturing.
3. On an Apple M5 at 2560 × 1440, in Intel Sponza with all effects of the demo on and one probe around the camera, whole frames by the clock, the median of 300 frames: a frame that draws no side is at most 0.3 ms longer than without the probe, and a frame that draws a side or filters is at most 2 ms longer.

## Verification

| Criterion | Check |
|---|---|
| 1 | `scripts/same_pictures.sh`, and the test `req_rnd_061_a_scene_without_a_probe_has_no_probe_pass` in `crates/vibe-engine/tests/render_features/reflection_probes.rs` |
| 2 | Inspection of the sizes in `crates/vibe-renderer/src/reflection_probes/` and the unit test `req_rnd_061_a_probe_takes_at_most_its_memory` |
| 3 | Measured with `vibe-benchmark` on the M5; the numbers in the notes |

## Notes

Measured on the Apple M5 at 2560 × 1440, Intel Sponza with the settings of its viewer, the camera still in the courtyard, one probe of 28 × 14 × 12 m around it: the median of 300 frames by the clock, after 450 frames of warming up, eight runs alternating with and without the probe (one run without it, at 39 ms, was left out as disturbed).

- **Frames that draw no side** (criterion 3, first part): 0.24 to 0.77 ms longer, a median of 0.43 ms. **The limit of 0.3 ms is missed.** Each lit pixel tests the box and reads the cube array once more; which part of the 0.4 ms that is has not been measured.
- **Frames while a light changes in every frame**, so that a side is drawn in each and every seventh frame filters: 0.93 to 1.24 ms longer than the same frames without the probe, a median of 1.1 ms. Within the limit of 2 ms.
- Memory (criterion 2): 1,047,552 bytes for a probe, 1,114,096 bytes for drawing them (`reflection_probes/mod.rs`).
