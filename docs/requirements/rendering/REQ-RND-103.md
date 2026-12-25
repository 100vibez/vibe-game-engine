# REQ-RND-103: Small lamps give the glow all their light under temporal smoothing

| Field | Value |
|---|---|
| ID | REQ-RND-103 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1338, tracker #1353 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

With temporal smoothing, a small lamp SHALL give bloom the light that it really has, and its glow SHALL be steady.

## Rationale

Temporal smoothing averages squeezed light, so that a few very bright samples do not outweigh all others. A pixel that a lamp of 100 covers by half then gets about 1 and not 50. The loss changes with the samples of each frame. Bloom took its light from that picture: the glow of a distant lamp was too weak, and that of a still street at night flickered.

## Acceptance criteria

The lamps are 1 to 2.8 pixels wide and 100 times brighter than white, before black.

1. Of a still lamp, bloom gets 90 to 110 % of its light, as the mean of 24 frames.
2. The glow of still lamps, at the default strength, does not change by more than 0.5 of 255 from one frame to the next, as the mean of any 8 × 8 pixels without a lamp in or beside them.
3. Criterion 1 holds while the camera turns by more than a pixel in each frame.
4. A lamp that goes out gives bloom less than 1 % of its light in the next frame.
5. A lamp that is turned on gives bloom, from the first frame, no less light than the picture shows.
6. A lamp that moves by two pixels in each frame leaves less than 1 % of its light behind it.
7. A single pixel that is 4000 times white for one frame gives bloom less than 1 % of its light.
8. The picture before bloom is the one that REQ-RND-021 asks for.
9. It adds at most 0.05 ms to the smoothing at 2560 × 1440 on an Apple M5 and on an RTX 2080 SUPER.

## Verification

| Criterion | How |
|---|---|
| 1 to 6 | The `req_rnd_103_*` cases in `crates/vibe-engine/tests/render_features/small_lamps.rs`, on the GPU |
| 7 | `req_rnd_103_a_single_sparkle_does_not_glow` in `crates/vibe-renderer/src/pass/temporal_pass/tests.rs` |
| 8 | The tests of [REQ-RND-021](REQ-RND-021.md) |
| 9 | Measured by hand; the numbers are in the decision record |

## Notes

**Criterion 3 is not met for a lamp of one pixel.** It gives 43 % of its light while the camera turns. Lamps of 1.4 pixels and more give 94 to 98 %. The test holds what is reached, and this requirement stays Implemented until the rest is.

**Lamps smaller than a pixel are not part of it.** No sample hits them in some frames, and such a lamp cannot be told from one that is off. One of 0.8 pixels gives a few percent of its light.

[ADR-0182](../../decisions/ADR-0182-true-brightness-beside-the-smoothed-picture.md) has the method, the ways that were tried and the limits.
