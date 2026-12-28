# REQ-RND-148: A look gives the highlight of a light an edge

| Field | Value |
|---|---|
| ID | REQ-RND-148 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1609 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A look SHALL be able to give the highlight of a light an edge, inside which the highlight has one brightness. The size of the highlight SHALL follow the roughness of the material. The look SHALL set where the edge lies, how soft it is, the brightness and the colour inside it, a factor for its size, a stretch along the horizon of the picture, and the roughness from which a surface has no highlight.

## Rationale

A drawn highlight is a shape with a border, not a glow that fades. Taking the shape from the highlight of the material keeps the materials of the models as they are: a smooth part gets a small glint and a rough part a broad one, without a second size to set.

## Acceptance criteria

Pictures of 1920 × 1080, values before the tone curve, a ball of 256 pixels.

1. A nearly black ball of roughness 0.6, `at` 0.5, `soft` 0.02: every pixel more than 2.5 pixels inside the edge is within 2 % of one value (at least 97 %), no pixel more than 2.5 pixels outside it is lit by the highlight, and the border is 1 to 2.5 pixels wide.
2. Roughness 0.3: `size` 2 gives a highlight twice as wide as `size` 1, within 1 pixel. Roughness 0.6 gives one more than twice as wide as 0.3.
3. `stretch` 0.5, seen from the front: width to height is 3 to 1, within 10 %.
4. The sun turns in steps of 5° through 90°: the middle of the highlight is where the sun is mirrored, within 1 pixel.
5. In a cast shadow the highlight adds less than 1 % of what it adds in the sun.
6. Its value is `level` × `tint` × the light of the sun ÷ π in each channel, within 2 %: what the sun gives a white matt surface that faces it. The same within 2 % when surfaces are lit as they are drawn.
7. Camera and sun at rest, smoothing over time on, 120 frames: no pixel of the ball away from its outline changes by more than 1 of 255.
8. A look without `highlight` leaves the highlight of the material. With `highlight` the edge takes its place: at `level` 0 only the matt light is left.
9. Time, RTX 2080 SUPER at 2560 × 1440, the sun alone, a look with a highlight on every pixel: inside the 0.15 ms of REQ-RND-144, criterion 9.
10. `upto` 0.6: a ball of roughness 0.4 has the whole highlight, within 2 %; balls of roughness 0.6 and 0.9 have none.

## Verification

Run the `req_rnd_148` cases in the engine's `render_features` tests and in the `look` tests of the renderer. Criterion 9 is `time_of_a_look_on_every_pixel`, which is ignored by default ([record](../../../devlog/testing/ignored-tests.md)). [ADR-0218](../../decisions/ADR-0218-looks-of-surfaces.md) gives the rule.

## Notes

Changed from the design on the issue, for the maintainer's decision:

- **`upto` and criterion 10 are new.** As designed, the highlight has its full brightness at every roughness and grows with it. At `at` 0.5 it reaches 26° from its middle at a roughness of 0.75 and a quarter turn at 0.92, which is all of a surface that the light reaches: with one look for a whole kart, the ground and the tyres turned white. `upto` (default 0.6) ends the highlight for rough surfaces, fading over the 0.15 below, and such a surface then has no highlight at all, so its bands are flat. At 1 the highlight is as designed.
- **Criterion 1** was "at least 97 % of the pixels of the highlight are within 2 % of one value, and its border is 1 to 2 pixels wide", on a ball of roughness 0.3. There the highlight is 16 pixels wide, so its border alone is a third of its pixels; the criterion now counts by place, on a highlight of 68 pixels. Measured: all 3,133 pixels inside are flat, none outside is lit, and the border is 2.4 pixels wide.
- **The border is 2.4 pixels and not 1 to 2.** The highlight of the test is 48 times brighter than the ball around it. With the border of a band (1.6 pixels here) its pixels change by up to 3 of 255 from frame to frame when the picture is smoothed over time; with 1.9 pixels by 2; with 2.4 pixels by 1, which criterion 7 asks. The two limits of the design do not hold together at this contrast, and rest was chosen. Without smoothing over time, as on the lowest level, the thinner border would do.
- **Criterion 2** names the width that `size` gives: twice as wide at 2. The design said "the roughness of the material × `size`", which would be four times as wide.
- **Criterion 8** was "equal byte for byte to the picture with the look of #1606 alone". The pictures of the benchmark, which have no look, are compared byte for byte in the pull request; a test cannot hold a picture of the code before it.
- **The stretch lies in the surface**, along the horizon of the picture laid into it. On a surface seen at a slant the highlight is shortened as any mark on it would be; criterion 3 looks from the front.
