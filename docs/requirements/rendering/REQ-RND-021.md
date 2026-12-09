# REQ-RND-021: Temporal anti-aliasing is smooth in motion

| Field | Value |
|---|---|
| ID | REQ-RND-021 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Finding #46, `devlog/research/engine-review-2026-12-02.md`; `docs/decisions/ADR-0006-light-and-frame.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

Temporal anti-aliasing SHALL smooth the edges of still and of moving things, and moving things SHALL leave no trail.

## Rationale

The first version worked on the finished picture, where very bright samples have already been cut off, and knew only how the camera moved. Objects that moved by themselves had hard edges or left a trail.

## Acceptance criteria

1. A still picture is closer to one with 16 samples for each pixel than half the difference without anti-aliasing.
2. A still picture does not change from frame to frame.
3. While an object moves by two pixels in each frame, its edges are smooth, it is less than a quarter of a pixel off, and it is less than one pixel wider.
4. The same is true while the camera moves.
5. It works on light before bloom and tone mapping.
6. After a pause, such as a change of the settings, no old picture is mixed in.

## Verification

Picture tests are in `crates/vibe-engine/tests/render_features/temporal.rs`.

| Criterion | Test |
|---|---|
| 1 | `taa_is_close_to_many_samples_for_each_pixel` |
| 2 | `taa_softens_edges_and_settles` |
| 3 | `taa_smooths_objects_that_move_and_leaves_no_trail` |
| 4 | `taa_smooths_while_the_camera_moves` |
| 3, for holes | `what_is_seen_through_a_moving_hole_does_not_smear` in `changes.rs` |
| 5, 6 | By inspection of `pass/temporal_pass.rs` and of the order of the passes |

## Notes

Transparent objects have no motion of their own. They are mixed with the motion of what is behind them.

Flicker of fine details in a moving picture is not part of it, because it cannot be measured yet (REQ-RND-019, criterion 9).

Pull request #295 keeps the history in 32-bit floats and reprojects in 64 bits; pull request #303 widens the weights of the samples, so that TAA flickers less in motion.

The study of anti-aliasing (`devlog/research/study-anti-aliasing.md`, "Still open", item 1) finds criterion 1 not met on smooth scenes of `vibe-reference`: at rest, TAA is a little further from 16 samples than no anti-aliasing (`sun-plastic` 0.0065 against 0.0054). The likely cause is that the reference averages after tone mapping, while TAA averages light before it.
