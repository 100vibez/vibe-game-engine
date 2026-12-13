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
| 1, for flat surfaces | `req_rnd_021_the_light_of_a_surface_stays_what_it_is` in `crates/vibe-renderer/src/pass/temporal_pass/tests.rs`: the light of a surface without edges is the same, bit by bit, after TAA |
| 2 | `taa_softens_edges_and_settles` |
| 3 | `taa_smooths_objects_that_move_and_leaves_no_trail` |
| 4 | `taa_smooths_while_the_camera_moves` |
| 3, for holes | `what_is_seen_through_a_moving_hole_does_not_smear` in `changes.rs` |
| 5 | `req_rnd_021_taa_mixes_light_before_bloom_and_tone_mapping`: at the edge of a bar with a light of 20 are values between 1.5 and 18, which only light that is not yet tone mapped can have, and the passes run in this order |
| 6 | `req_rnd_021_no_old_picture_is_mixed_in_after_a_pause`: the first frame after a pause is equal, bit by bit, to the first frame of a new renderer |

Every criterion has a test. The status stays `Implemented`, because criterion 1 is met in the scene of its test, but not in all scenes of `vibe-reference` (see *Notes*).

## Notes

Transparent objects have no motion of their own. They are mixed with the motion of what is behind them.

Flicker of fine details in a moving picture is not part of it, because it cannot be measured yet (REQ-RND-019, criterion 9).

Pull request #295 keeps the history in 32-bit floats and reprojects in 64 bits; pull request #303 widens the weights of the samples, so that TAA flickers less in motion.

The study of anti-aliasing (`devlog/research/study-anti-aliasing.md`, "Still open", item 1) finds criterion 1 not met on smooth scenes of `vibe-reference`: at rest, TAA is a little further from 16 samples than no anti-aliasing (`sun-plastic` 0.0065 against 0.0054). The likely cause is that the reference averages after tone mapping, while TAA averages light before it. Judged in light, TAA is closer than no anti-aliasing in the four scenes with edges, but not twice as close: on 2026-12-13 the error was 0.58 to 0.80 of the one without. Against 16 samples that are weighted as TAA weighs them, it was 0.20 to 0.35. So the rest is the softness that #303 chose for motion. In two scenes with hardly any edges, a small fault in the last write of TAA was larger than the error without anti-aliasing. It is repaired (#575): the ratios are now 0.47 to 0.71, and 0.17 to 0.22 with the weights of TAA. Only `occlusion-thin`, which shows no edges, has 0.50 and 0.67. The numbers, and the decision that the maintainer has to make about criterion 1, are in `devlog/research/plan-still-anti-aliasing.md`.
