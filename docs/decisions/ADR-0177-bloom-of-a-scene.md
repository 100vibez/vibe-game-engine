# ADR-0177: A scene sets the strength and the width of bloom, and small lamps keep their glow

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1352 on 2026-12-25 |
| Superseded in part | By [ADR-0182](ADR-0182-true-brightness-beside-the-smoothed-picture.md): the limit "the smoothing itself takes light from small lamps" |
| Date | 2026-12-24 |
| Serves | [REQ-RND-097](../requirements/rendering/REQ-RND-097.md), issue #1337 |
| Supersedes | In [ADR-0126](ADR-0126-bloom-without-a-threshold-that-adds-no-light.md): the equal weights of five levels, `intensity`, and the average of Karis. No threshold and no added light stay |

## Context

- A project had bloom on or off. A scene could not say how strong or how wide.
- The glow was the average of five levels, each half the size of the one before. Its width followed the pixels: nine tenths of the glow of a small lamp lay within 4.5 % of the height of the picture at 1080 lines, 3.4 % at 1440 and 2.3 % at 2160.
- The first level weighed groups of four samples by `1 / (1 + light)`, so that a glint would not flash. In four test scenes, the pixels brighter than 4 kept 36 % (a night street), 52 % (the sun in water), 61 % (glints on snow) and 27 % (a polished car) of their light in the glow.

## Options considered

**Against flicker**, on 24 frames of a slow pan at 1080 lines and a strength of 20 %. The light of the frames is the engine's; the glow of each way was computed from it with the filters of the shader. The number is how far the glow moves between two frames, beyond the motion itself, in steps of 255, at the worst thousandth of the pixels:

| | Street | Water | Glints | Car |
|---|---|---|---|---|
| **With temporal smoothing** | | | | |
| The old weighting | 1.98 | 2.01 | 0.26 | 0.19 |
| No weighting (chosen) | 2.29 | 1.66 | 0.28 | 0.19 |
| Nine samples per pixel, no weighting | 1.09 | 0.40 | 1.37 | 1.88 |
| **Without smoothing** | | | | |
| The old weighting | 1.96 | 2.16 | 1.38 | 3.00 |
| No weighting | 1.80 | 1.70 | 2.09 | 18.69 |
| Limit of 256 on each pixel | 1.80 | 2.33 | 2.09 | 1.38 |
| Limit of 256 on four pixels | 1.80 | 2.00 | 2.09 | 6.47 |
| Limit of 128 on four pixels (chosen) | 1.80 | 1.99 | 2.09 | 2.12 |
| Limit of 64 on four pixels | 1.85 | 1.74 | 2.09 | 0.82 |

A limit relative to the neighbours was also tried. A strict one took light from the glints, and a loose one left the car at 4.03. The limit of 64 takes 2 % of the light of the whole glow from the street, whose bulbs are lamps and not glints.

**For the width:** the radius of the blur in each level can grow with the resolution, but its samples then lie apart and the glow gets a pattern. Weights for the levels keep the filter.

**The old picture as a second way:** keeping the old weights for scenes that set nothing would mean two ways to maintain. The pictures differ too little for that (below).

## Decision

- **Two numbers, in percent.** `strength` is the part of the light that is spread, 20 by default as before. `width` is how far nine tenths of the glow of a small lamp reach, in percent of the height of the picture. Its default of 4.5 is the width that 1080 lines had.
- **A setting of the scene.** `SceneBloom` is carried by an entity, as `FogSettings` is, and takes the place of the strength and width in `BloomSettings`. The project keeps the switch. `threshold` and `knee` stay in `BloomSettings`, for game code.
- **Weights for the levels.** Each level reaches twice as far as the one before. The glow is the same five equal levels, moved along by the logarithm of height and width, with a part of a level at both ends. The weights add up to 1. Each level is weighed as it is added on the way up, so no pass is added for them.
- **No weighting against flicker while temporal smoothing is on.** Smoothing has steadied the picture before bloom reads it.
- **A limit without temporal smoothing:** 128 times white, after the exposure, on each sample of the first level. A sample is the average of four pixels, so a lone pixel is limited at 512.
- **No strength, no pass.**

## Consequences

- **Old pictures change.** Difference between the pictures before and after, in steps of 255, with the renderer settings of the demo:

| Scene | Lines | Mean | Pixels off by more than 2 | By more than 8 | Most |
|---|---|---|---|---|---|
| Courtyard | 1080 | 0.04 | 0.0 % | 0.00 % | 6 |
| Courtyard | 1440 | 0.40 | 2.7 % | 0.15 % | 12 |
| Room | 1080 | 0.03 | 0.0 % | 0.00 % | 3 |
| Room | 1440 | 0.28 | 2.1 % | 0.07 % | 10 |
| Archive | 1080 | 0.03 | 0.0 % | 0.00 % | 3 |
| Archive | 1440 | 0.20 | 0.8 % | 0.00 % | 6 |
| Tower | 1080 | 0.03 | 0.0 % | 0.00 % | 2 |
| Tower | 1440 | 0.32 | 4.0 % | 0.00 % | 7 |
| SunlitArchive | 1080 | 0.03 | 0.0 % | 0.00 % | 2 |
| SunlitArchive | 1440 | 0.33 | 1.8 % | 0.03 % | 10 |

- **Time.** The pass takes 0.145 ms where it took 0.137 at 2560 × 1440, and 0.137 where it took 0.130 in a second scene (RTX 2080 SUPER, GPU timestamps, median of 80 frames, development build, three runs each). The added time is a sixth level. The Apple M5 is not measured.
- A change of strength or width makes no pipeline. A change of the number of levels makes new textures.
- In the night street the glow is nearer to that of the exact picture: the worst thousandth of the pixels is off by 27 steps of 255 where it was off by 56. On water it is 21 instead of 33. On the glints it is a little worse, 11.5 instead of 10.6.

## Limits

- **The sun mirrored in water loses most of its glow without temporal smoothing.** The whole glow of that picture keeps 80 % of its light. Almost all of the loss is the mirrored sun.
- **Without temporal smoothing, fine glints flicker more than before**: 2.1 steps instead of 1.4.
- **With it, the glow of the street moves slightly more than before**: 2.3 steps instead of 2.0. The smoothing itself takes light from small lamps, and by a different part in each frame. The glow now shows that.
- Widths that would need a level finer than half the size, or coarser than the last one, stop there.
- Which strength suits which scene (5 for a clean lens, 10 for a night) is our judgement from one scene.
