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
2. The glow of still lamps, at the default strength, does not change by more than 0.5 of 255 from one frame to the next, as the mean of any 8 × 8 pixels without a lamp in or beside them. It is measured over 64 frames on the picture before it is rounded to the steps of the display.
3. While the camera turns by more than a pixel in each frame, bloom gets 90 to 110 % of the light of a lamp, as the mean of 24 frames at four places of the samples, and 60 to 140 % in each single frame.
4. A lamp that goes out gives bloom less than 1 % of its light in the next frame.
5. A lamp that is turned on gives bloom, from the first frame, no less light than the picture shows.
6. A lamp that moves by two pixels in each frame leaves less than 1 % of its light behind it.
7. A single pixel that is 4000 times white for one frame gives bloom less than 1 % of its light, also where the camera turns and the pixel was outside the picture before. The first frame of a picture is left out: all its light counts at once.
8. The picture before bloom is the one that REQ-RND-021 asks for.
9. It adds at most 0.05 ms to the smoothing at 2560 × 1440 on an Apple M5 and on an RTX 2080 SUPER.
10. A still lamp that is turned on, or that was hidden for one frame, gives bloom at least 75 % of its light after 180 frames.

## Verification

| Criterion | How |
|---|---|
| 1 to 6, 10 | The `req_rnd_103_*` cases in `crates/vibe-engine/tests/render_features/small_lamps.rs`, on the GPU; that of criterion 2 on the picture before the rounding, which a feature after tone mapping keeps for it (`before_rounding.rs`). That bloom gets the light when the picture is drawn at another size than that of the display: `req_rnd_103_the_light_for_bloom_goes_through_a_change_of_the_size` in `scene_bloom.rs` |
| 7 | `req_rnd_103_a_single_sparkle_does_not_glow` in `crates/vibe-renderer/src/pass/temporal_pass/tests.rs` |
| 8 | The tests of [REQ-RND-021](REQ-RND-021.md) |
| 9 | Measured by hand; the numbers are in the decision record |

## Notes

**Criterion 3 is not met for a lamp of one pixel** (#1383). It gives half of its light while the camera turns: 49 % as the mean over all 16 places of the samples, 20 to 70 % at single ones, and nothing at all in some frames. Lamps of 1.4 pixels and more give 94 to 98 %, and 70 to 132 % in single frames. The test holds what is reached, and this requirement stays Implemented until the rest is.

**Criterion 2 is measured before the rounding** (#1516). There the glow changes by 0.41 to 0.46 of a step in its worst part, over 256 frames, on an RTX 2080 SUPER and on the software driver. That part is beside a lamp, where the glow stands at 42 of 255, so the change is about 2 % of its light; the mean change over all parts is under 0.002 of a step. The rounded picture cannot say this: without noise, a flat part of 8 × 8 pixels shows a small change of its light as nothing or as a whole step, and the same frames read 0.39 to 0.59 by the span of 16 frames that is taken. What the noise before the rounding may add between frames is criterion 12 of [REQ-RND-108](REQ-RND-108.md).

**The test of criterion 5 guards the rule, not the repair:** it also passes with the shader from before. It asks for the light of the lamp from the third frame on: at some sample places, a lamp that is switched on is almost dark for one to three frames, in the picture and in the glow (#1383). At the place where the test starts it is two at most.

**Lamps smaller than a pixel are not part of it** (#1383). No sample hits them in some frames, and such a lamp cannot be told from one that is off. One of 0.8 pixels gives a few percent of its light.

[ADR-0182](../../decisions/ADR-0182-true-brightness-beside-the-smoothed-picture.md) has the method, the ways that were tried and the limits.
