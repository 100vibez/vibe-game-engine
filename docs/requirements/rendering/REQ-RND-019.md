# REQ-RND-019: Pictures are compared with a path-traced reference

| Field | Value |
|---|---|
| ID | REQ-RND-019 |
| Area | Rendering |
| Priority | Critical |
| Status | Accepted |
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

## Notes

The path tracer is Blender Cycles. It gives the answers that can be calculated by hand within 0.1%. The second way of Lagarde and de Rousiers, a reference mode inside the engine that samples by brute force, is faster in daily work and can follow.

Belongs to step 1 (measure) of the renderer design, next to REQ-RND-013 to REQ-RND-015. FLIP had no Rust version that we knew of, so `tools/reference/src/flip.rs` is one, written after NVIDIA's code under its BSD license and checked against it.
