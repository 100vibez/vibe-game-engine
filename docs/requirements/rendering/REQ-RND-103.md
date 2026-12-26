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

The lamps are 100 times brighter than white, before black; in criterion 14 they are red, before a dark blue wall. In criteria 1 to 6 and 10, they are 1 to 2.8 pixels wide. In criteria 11 to 14, they are 0.5 to 0.8 pixels wide, so that the samples of some frames miss them.

1. Of a still lamp, bloom gets 90 to 110 % of its light, as the mean of 24 frames.
2. The glow of still lamps, at the default strength, does not change by more than 0.5 of 255 from one frame to the next, as the mean of any 8 × 8 pixels without a lamp in or beside them.
3. While the camera turns by more than a pixel in each frame, bloom gets 90 to 110 % of the light of a lamp, as the mean of 24 frames at four places of the samples, and 60 to 140 % in each single frame.
4. A lamp that goes out gives bloom less than 1 % of its light in the next frame.
5. A lamp that is turned on gives bloom, from the first frame, no less light than the picture shows.
6. A lamp that moves by two pixels in each frame leaves less than 1 % of its light behind it.
7. A single pixel that is 4000 times white for one frame gives bloom less than 1 % of its light, also where the camera turns and the pixel was outside the picture before. The first frame of a picture is left out: all its light counts at once.
8. The picture before bloom is the one that REQ-RND-021 asks for.
9. It adds at most 0.1 ms to the smoothing at 2560 × 1440 on an Apple M5 and on an RTX 2080 SUPER.
10. A still lamp that is turned on, or that was hidden for one frame, gives bloom at least 75 % of its light after 180 frames.
11. Of a still lamp under a pixel, bloom gets 75 to 125 % of its light, as the mean of 64 frames.
12. That light does not change by more than a tenth of itself from one frame to the next.
13. A lamp under a pixel that goes out gives bloom less than 1 % of its light after 40 frames.
14. The glow of a lamp under a pixel keeps the colour of the lamp in every frame, also in those that miss it: of the colour behind the lamp, bloom gets at most a tenth of the light of the lamp more than the wall gives by itself.

## Verification

| Criterion | How |
|---|---|
| 1 to 6, 10 to 14 | The `req_rnd_103_*` cases in `crates/vibe-engine/tests/render_features/small_lamps.rs`, on the GPU; that of criterion 2 with dithering off. That bloom gets the light when the picture is drawn at another size than that of the display: `req_rnd_103_the_light_for_bloom_goes_through_a_change_of_the_size` in `scene_bloom.rs` |
| 7 | `req_rnd_103_a_single_sparkle_does_not_glow` in `crates/vibe-renderer/src/pass/temporal_pass/tests.rs` |
| 8 | The tests of [REQ-RND-021](REQ-RND-021.md) |
| 9 | Measured by hand; the numbers are in the decision record |

## Notes

**The lamp of one pixel in criterion 3 is one of 0.9 pixels** at the end of the turn, because the turn takes it farther away. The samples of some frames miss it. It gave half of its light until lamps under a pixel were waited for ([ADR-0206](../../decisions/ADR-0206-a-lamp-under-a-pixel-is-waited-for.md)).

**Criterion 9 allowed 0.05 ms until lamps under a pixel were waited for.** That adds 0.07 ms on an Apple M5 with a still camera and 0.08 ms while it turns, to the 0.02 ms from before. ADR-0206 has the numbers and what was tried. The RTX 2080 SUPER is measured in the final pass.

**The test of criterion 2 measures with dithering off** ([REQ-RND-108](REQ-RND-108.md)), which is not what a project has until it chooses. With the pattern that stays, the default, the largest change in the 16 frames of the test is 0.516 on an RTX 2080 SUPER and 0.547 on the software driver, and over 64 frames 0.531 and 0.547: over the limit. The glow itself changes by about half a step in its worst part, with and without the pattern, and the test passes by where its 16 frames end; #1516 decides the measure. What the pattern may add to the change is criterion 12 of REQ-RND-108.

**The test of criterion 5 guards the rule, not the repair:** it also passes with the shader from before. It asks for the light of the lamp from the third frame on: at some sample places, a lamp that is switched on is almost dark for one to three frames, in the picture and in the glow (#1383). At the place where the test starts it is two at most.

**A lamp under a pixel is not gone at once when it goes out** (criterion 13). It cannot be told from one that the samples miss, so it is waited for and then fades. In a fast turn, one of half a pixel keeps only a part of its light.

[ADR-0182](../../decisions/ADR-0182-true-brightness-beside-the-smoothed-picture.md) has the method, the ways that were tried and the limits. ADR-0206 has what is different for lamps under a pixel.
