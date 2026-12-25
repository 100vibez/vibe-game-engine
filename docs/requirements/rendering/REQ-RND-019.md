# REQ-RND-019: Pictures are compared with a path-traced reference

| Field | Value |
|---|---|
| ID | REQ-RND-019 |
| Area | Rendering |
| Priority | Critical |
| Status | Implemented |
| Source | `devlog/research/rendering-survey-2026-12-03.md`; `docs/decisions/ADR-0005-choosing-rendering-techniques.md` |
| Crates | `vibe-reference` (`tools/reference`), `vibe-engine`, `vibe-renderer` |

## Requirement

For a fixed set of scenes, it SHALL be possible to compare a picture of the engine with a path-traced picture of the same scene, and to get the difference as a map and as numbers.

## Rationale

The picture tests show that an effect does something and does not break. Nothing shows whether the result is right. Lagarde and de Rousiers (2014) and the authors of XeGTAO chose and tuned their techniques against a path tracer. Without that, a choice between two algorithms is a matter of taste.

## Acceptance criteria

1. The set has the base scene of Sponza and small scenes that each test one thing: a white furnace, a row of metals and dielectrics with rising roughness, a corner, thin objects in front of a wall, and a light whose brightness can be calculated by hand.
2. Geometry, camera, materials, lights and sky are the same in the engine and in the path tracer, and come from one description.
3. Both pictures are compared before tone mapping, in linear HDR.
4. The result has a map of the differences and at least two numbers: one that follows what a person sees (FLIP), and one that is a plain error.
5. Parts of the light can be compared alone: direct light, ambient occlusion, light from the sky, and indirect light.
6. The reference has a known number of samples, and the noise that is left in it is stated.
7. The path tracer is checked itself, with the scene that can be calculated by hand and with the white furnace.
8. One command compares all scenes and writes a report. References are made once and kept outside the repository if they are large.
9. A technique can be measured with the camera moving along a path, so that flicker and trails count too.

## Verification

Criteria 1 to 6 and 8 by running the command on the reference machine, with the report in the issue. Criterion 7 by the two scenes named there. Criterion 9 by a path of at least 60 frames with a reference for each measured frame.

State with `tools/reference` on `develop`, 2026-12-09 (issue #116):

| Criterion | State |
|---|---|
| 1 | Met: `sponza-sun`, `sponza-full`, the furnaces `furnace-metal` and `furnace-plastic`, `sun-metal` and `sun-plastic` with rising roughness, the corner and the thin objects of ambient occlusion, and `point-light` |
| 2, 3, 4 | Met: one description in `tools/reference/src/scenes.rs` for both renderers; linear HDR; a map of the differences, FLIP and the mean difference in `target/reference/report.html` |
| 5 | In part: direct light, ambient occlusion alone and light from the sky. Indirect light alone is not there yet (`tools/reference/README.md`, "Not there yet"; no issue since #201 was closed on 2026-12-25) |
| 6, 7 | Met: `samples` of each scene; the check of the path tracer in `tools/reference/src/cycles.rs` |
| 8 | Met: `cargo run --release -p vibe-reference` |
| 9 | In part: `vibe-reference motion` follows a path of 120 frames and compares every tenth with the same view held still for 64 frames with TAA, not with the path tracer. Flicker between frames is measured by `vibe-benchmark stability` (`tools/benchmark/README.md`), which compares each frame with the one before and needs no reference |

The status becomes `Verified` when criteria 5 and 9 are met.

## Notes

The path tracer is Blender Cycles. It gives the answers that can be calculated by hand within 0.1%. The second way of Lagarde and de Rousiers, a reference mode inside the engine that samples by brute force, is faster in daily work and can follow.

Belongs to step 1 (measure) of the renderer design, next to REQ-RND-013 to REQ-RND-015. FLIP had no Rust version that we knew of, so `tools/reference/src/flip.rs` is one, written after NVIDIA's code under its BSD license and checked against it.
