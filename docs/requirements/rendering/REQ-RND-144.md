# REQ-RND-144: Surfaces can be lit in bands

| Field | Value |
|---|---|
| ID | REQ-RND-144 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1606 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene` |

## Requirement

A scene SHALL be able to name looks, and a material SHALL be able to choose one. The surfaces of such a material SHALL be lit in two or three flat bands with set borders, levels and colours, by the sun and by lamps, in every way the engine lights a surface. A surface without a look SHALL be lit as before.

## Rationale

A cartoon game shows the shape of a thing by a few flat values and not by a smooth fall of light. Painted bands in the textures do not follow the sun, a lamp or a shadow. The look has to hold on the weakest device, so it may not need a picture or a pass of its own.

## Acceptance criteria

Pictures of 1920 × 1080, values before the tone curve unless said. Times on an RTX 2080 SUPER at 2560 × 1440.

1. A grey ball under a sun and one ambient colour, two edges at 0 and 0.5, levels 0, 0.5 and 1, `soft` 0.02: outside the blends of the two borders, at least 97 % of its pixels are within 2 % of one of three values, and the three values stand as the levels.
2. The border of a band lies within 1 pixel of where the cosine between the surface and the light has the value `at` (ball of 256 pixels).
3. With `soft` 0.2 the blend covers the cosine from `at` − 0.1 to `at` + 0.1, within 0.02. With `soft` 0 the border is 1 to 2 pixels wide.
4. The sun turns by 90° in steps of 5°: at every step each band holds the share of the ball that the cosine gives, within 1 % of the ball. A metal ball: its highlight with the look is within 1 % of the highlight without.
5. Camera and sun at rest, smoothing over time on, 120 frames: no pixel inside the ball changes by more than 1 of 255.
6. A pole on banded ground: across the border of its shadow no pixel has the colour of the middle band, and the border is `cast_soft` × its width without the look, within 1 pixel.
7. No look in the scene: the picture is equal byte for byte to the one before this work, and the frame has the same passes and targets. Two balls, one with a look and one without, smoothing off: the one without is equal to the last bit.
8. After the tone curve, default levels: neighbouring bands differ by at least 20 of 255, also with local exposure on.
9. Time under the sun alone: a look on every pixel adds at most 0.15 ms to the light of the surfaces and 0.10 ms to the G-buffer.
10. One lamp over banded ground: inside the band the ground has the light of the lamp without the cosine, which falls with the square of the distance within 3 %, with no step above 2 % between neighbouring pixels; the band ends where the cosine has the value `at`.

## Verification

Run the `req_rnd_144` cases in the engine's `render_features` tests, and `time_of_a_look_on_every_pixel` for criterion 9. The first sentence of criterion 7 is shown by `scripts/same_pictures.sh`. [ADR-0218](../../decisions/ADR-0218-looks-of-surfaces.md) gives the rules of the light and the measurements.

## Notes

- Criterion 1 was first written for the whole ball. Of the whole ball 96.6 % has one of the three values: 2.3 % are the blends of the two borders, which `soft` sets and which take the same share of a ball of any size, and 1.1 % is the outline, where the mirrored sky is up to a third brighter, as on a ball without a look.
- Criterion 4 was first written as "each band that can be seen holds at least 3 %". The share that the cosine gives is the stricter test.
- Criterion 5 leaves out the outline of the ball against the background, which changes by 7 to 8 of 255 with a look and without.
- Criterion 9 names the sun alone. Each further light that reaches every pixel adds about 0.03 ms.
- Criterion 10 was first written as "two values at any one distance". On flat ground one distance has one cosine, so the test follows a line from below the lamp outwards.
