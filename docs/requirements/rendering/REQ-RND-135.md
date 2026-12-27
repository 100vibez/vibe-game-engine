# REQ-RND-135: The picture can be sharpened

| Field | Value |
|---|---|
| ID | REQ-RND-135 |
| Area | Rendering |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1328, tracker #1353 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

A project SHALL be able to choose how much the picture is sharpened, and a scene SHALL be able to have a value of its own in place of it. A project that chooses nothing SHALL have the picture that it has without sharpening.

## Rationale

Temporal smoothing takes a third of the finest detail from a still picture, and more in motion. How sharp a picture should be is a matter of its look: a scene in fog wants less than one of stone in the sun.

## Acceptance criteria

1. With 0, the default, the picture is the same in every byte as without sharpening. Below 0 and a value that is no number count as 0, and above 1 as 1.
2. The picture is sharpened with and without local exposure.
3. More sharpness gives fine detail more contrast. The hue of the detail stays.
4. An even surface changes by at most 1 of 255 at any sharpness.
5. A scene that says `Own` has its own sharpness whatever the project has, also 0. Any other scene, and a file from before, has that of the project.
6. A debug view is not sharpened.
7. The Project Settings and the Environment pane of the editor have the values, and a change in the pane is one undo step.
8. At 0.5, a still picture of Sponza with temporal smoothing is nearer to one of 16 samples for each pixel than without sharpening, by FLIP, and at most 0.1 % of its pixels leave the range of their true neighbours by more than 8 of 255.
9. At 0.5, the street of `vibe-benchmark stability` has no more jumps in the walks `still`, `along` and `turn` than without.
10. It adds at most 0.15 ms to tone mapping at 2560 × 1440 on an Apple M5 and on an RTX 2080 SUPER.

## Verification

| Criterion | How |
|---|---|
| 1 to 6 | The `req_rnd_135_*` cases in `crates/vibe-engine/tests/render_features/sharpness.rs`, on the GPU |
| 5 | Also `req_rnd_135_*` in `crates/vibe-renderer/src/film/tests.rs` (reading and writing) |
| 7 | `req_rnd_135_*` in `crates/vibe-editor/tests/project_settings.rs` and `crates/vibe-editor/tests/environment/film.rs` |
| 8 to 10 | Measured by hand; the numbers are in the decision record. Criterion 10 on the RTX 2080 SUPER: 0.05 to 0.06 ms |

## Notes

[ADR-0207](../../decisions/ADR-0207-sharpening-inside-tone-mapping.md) has the method, its source, the numbers and the limits.
