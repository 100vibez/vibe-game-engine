# REQ-RND-062: Reflection probes cost nothing without a probe, and stay within limits of time and memory with one

| Field | Value |
|---|---|
| ID | REQ-RND-062 |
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
| 1 | `scripts/same_pictures.sh`, and the test `req_rnd_062_a_scene_without_a_probe_has_no_probe_pass` in `crates/vibe-engine/tests/render_features/reflection_probes.rs` |
| 2 | Inspection of the sizes in `crates/vibe-renderer/src/reflection_probes/` and the unit test `req_rnd_062_a_probe_takes_at_most_its_memory` |
| 3 | Measured with `vibe-benchmark` on the M5; the numbers in the notes |

## Notes

Measured on the Apple M5 at 2560 × 1440, whole frames by the clock. Two renderers of the same scene, one with a probe and one without, draw frame by frame in turn after 450 frames of warming up each, so that both see the same heat of the machine and the same load of other programs; each line is the median of 300 frames of each. Measuring them one after the other, as first done, showed differences of up to 1 ms that came from the order alone: frames got slower the longer the machine ran.

- **Intel Sponza** with the settings of its viewer, the camera still in the courtyard, one probe of 28 × 14 × 12 m around it, so that every pixel is in its box: frames that draw no side are **0.20 to 0.23 ms** longer (eight rounds, median 0.215 ms). Within the limit of 0.3 ms.
- **The room of the demo** (#827), its render settings, one probe of 10 × 3.5 × 10 m: **0.04 to 0.07 ms** longer (eight rounds).
- **Where the time went**, in Sponza, with the probe and the variants of one renderer taken frame by frame in turn: the reading of the probe by every lit pixel cost 0.24 to 0.35 ms, the reading in the resolve pass of the reflections on the screen 0.01 to 0.05 ms, and the pass of the probes in a frame without capture nothing measurable (no draw call and no byte more than without a probe). The fix: where the probes give all of the mirrored light, the lit pixel no longer reads the sky's map for mirrors and the table of the sky's light (`light_around`). With the same method, the whole difference was 0.35 to 0.38 ms before it and is 0.20 to 0.23 ms after it. What is left is mostly the shader of surfaces with probes as such: the reading itself costs 0.04 to 0.06 ms now.
- **Frames while a light changes in every frame**, so that a side is drawn in each and every seventh frame filters: 0.93 to 1.24 ms longer than the same frames without the probe, a median of 1.1 ms (measured one after the other, before the fix). Within the limit of 2 ms.
- Memory (criterion 2): 1,047,552 bytes for a probe, 1,114,096 bytes for drawing them (`reflection_probes/mod.rs`).
