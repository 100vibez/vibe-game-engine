# ADR-0195: The glow beside the picture is smoothed over time, as the picture is

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1566 on 2026-12-27 |
| Date | 2026-12-27 |
| Serves | [REQ-RND-106](../requirements/rendering/REQ-RND-106.md) and [REQ-RND-111](../requirements/rendering/REQ-RND-111.md), issues #1482, #1483, #1484, #1485, #1487 and #1522, tracker #1353 |
| Extends | [ADR-0187](ADR-0187-glow-of-what-is-beside-the-picture.md) and [ADR-0193](ADR-0193-glow-of-what-is-seen-through-beside-the-picture.md): what happens to the small picture before bloom reads it |

## Context

Bloom draws what glows just beside the picture into a small picture, with half the pixels and 4 samples each. Nothing smoothed that picture over time, and the picture itself is smoothed. Four faults had this one cause:

- a slow lamp wavered while it was beside the picture, by up to 5 % of its glow in a frame (#1482);
- an upright or level edge faded in stairs of 7 to 11 % (#1522), and a square sprite jumped by up to 3.6 of 255 at the edge;
- a lamp that a wall uncovers grew faster than one in the picture (#1487);
- in the hand-over a lamp was weighted where its pixels are. A small one is drawn wider beside the picture than it is, so it counted too much (#1483).

## Decision

**The small picture is smoothed over time**, when the picture is (`Smoothing::Temporal`).

- Its camera gets a small shift in each frame, from the row of 16 places that the temporal smoothing of the picture uses. An edge then crosses the samples a little at a time.
- Each frame is mixed into the light of the frames before, with a weight of 1/8. The old light is read where the body was in the frame before. For that, bodies, transparent bodies and sprites also write how far they have moved. Where several overlap, each counts by its light. Where there is none, the motion is that of the far background.
- Old light is never brighter than the brightest of the nine pixels around in this frame. So a lamp that goes off, or behind a wall, takes its glow with it in the same frame.
- The frame is read where its shift puts it. The glow falls by about 15 % over a pixel, so without this it trembled.
- What comes out of the middle of the picture, or from farther out than the border, has no old light beside the picture. It counts at once: the picture has shown the one, and the other counts for nothing yet.
- When the frame before had no light there, the new light comes in over some frames, as in the picture. In the first frame of a picture and after a change of size it counts at once.

**How much of a lamp counts is found where the lamp is.** Each body writes how much of the light at its own place the small picture gives, and bloom takes that in place of the weight at the pixel. A small lamp that is drawn wider is so handed over as the one in the picture.

**The light of a lamp is limited before it is spread.** Without temporal smoothing bloom reads at most 128 times white (ADR-0177), and the picture stores no number above 65,504. Both limits now act on the light that the lamp has in the picture, and not on that of the wider body. This is for solid and transparent bodies, sprites and the sun.

There is no new setting and no change to a public type. With `edge` at 0 nothing of this is drawn.

## Options considered

1. **8 samples in place of 4.** Not every GPU has them for this format, and they halve the stairs only.
2. **A part that is seen for each small lamp, kept by its body.** It repairs only the lamp that comes out from behind a wall.
3. **Smoothing over time.** One change for all four. Chosen.

For the weight of a frame, 1/8 was taken because it holds all limits below. No other weight was measured.

## Result

On an RTX 2080 SUPER, 27 December 2026. The largest change in one frame, as a part of the glow:

| What | Before | Now |
|---|---|---|
| Lamp of 2 to 12 pixels beside the picture, 0.1 pixels in a frame | 0.052 | 0.020 to 0.021 |
| Lamp of 16 pixels, the same | 0.034 | 0.018 |
| Upright bar, 1.3 to 12 pixels | 0.112 to 0.120 | 0.023 to 0.027 |
| Level bar | 0.072 to 0.075 | 0.019 to 0.021 |
| Lamp of 3 pixels that a wall uncovers by 0.1, 1 and 4 pixels in a frame | 0.14, 0.44, 0.84 | 0.05, 0.11, 0.13 |
| The same in the picture | 0.07 to 0.08, 0.27 to 0.35, 0.30 to 0.36 | the same |

About 0.015 of each step is the way of the lamp itself, as the glow falls with its distance from the edge.

**The hand-over.** A lamp of 3 or 12 pixels has 0.98 to 0.99 of the glow that it has at the same place without a border, at 540 and 1080 lines. The rise of its glow just before the edge that is still seen is there without a border too, and larger: up to 19 %, against 10 %. Bloom repeats the last pixel of each level there.

**A fast lamp** that moves by 6 pixels in each frame along the edge keeps 0.97 of its glow as a solid or a transparent ball, and 0.95 as a sprite.

**A very bright lamp.** Without temporal smoothing, a lamp of 10,000 times white glowed 3.3 times as much beside the picture as one of 1,000, and in the picture as much. Now it is the same on both sides. With temporal smoothing, a lamp of 1.2 million times white glowed 17 times as much beside the picture as one of 60,000, and in the picture 1.09 times. Now it is 1.09 on both sides.

**The street of the tool**, 1920 × 1080, by `vibe-benchmark stability`: jumps above 2 of 255 in each of four starting places, with the largest, and the largest plain step.

| Walk | Jumps before | Now | Plain step before | Now |
|---|---|---|---|---|
| Turn of 3 degrees a second | 2, 2, 1, 0 (2.2) | **none** | 2.1 to 2.4 | 1.1 to 1.2 |
| Turn back, 5 degrees a second | 0, 0, 1, 1 (2.0) | **none** | 2.5 to 2.6 | 1.7 to 1.8 |
| Turn of 20 degrees a second | 6, 6, 6, 6 (3.6) | 3, 4, 3, 3 (2.4) | 19.3 | 18.5 to 19.5 |
| Along the street | 4, 4, 4, 3 (3.9) | the same: a lit wall (#1490) | 26.0 | 25.6 to 26.0 |
| Still camera, and the first frames | none | none | 0.5 and 0.7 | the same |

**A square, a square sprite, a pane and the sun** in a turn of 3 degrees a second, out and in, each from four starting places: no jump in 32 walks. Before, a solid square had one of 4.0.

## The time and the memory

What the border adds to bloom at 2560 × 1440, the median of 200 frames, two runs of each on an RTX 2080 SUPER at a clock of 1650 MHz:

| Beside the picture | Before | Now | Limit of the requirement, before and now |
|---|---|---|---|
| Nothing glows | 0.027 ms | 0.027 and 0.043 ms | 0.04, the same |
| 30 lamps at one side | 0.102 ms | 0.161 ms | 0.13, 0.2 |
| 1,000 bodies, one is a lamp | 0.217 ms | 0.280 ms | 0.25, 0.32 |
| 1,000 lamps at three sides | 0.420 ms | 0.528 and 0.545 ms | 0.5, 0.65 |
| 1,000 lamps at many depths | 0.549 ms | 0.752 and 0.759 ms | 0.7, 0.9 |
| 10,000 lamps at three sides, up to 1980 MHz | 2.47 ms | 2.99 ms | 3.5, 4.0 |
| 10,000 at many depths, up to 1980 MHz | 4.88 ms | 5.46 and 5.50 ms | 6.5, 7.5 |
| 1,000 sparks | 0.258 ms | 0.356 ms | 0.35, 0.42 |
| 30 lamps and 1,000 dark sprites | 0.238 ms | 0.325 ms | 0.35, 0.42 |
| 30 lamps behind a pane | 0.303 ms | 0.369 and 0.375 ms | 0.4, 0.45 |
| The sun | 0.048 ms | 0.044 and 0.048 ms | 0.08, the same |

The first form smoothed the whole small picture and took 0.18 ms more with 30 lamps. Now only the band around the edge is smoothed, 56 pixels into the picture at 1440 lines, and only at the sides that have a lamp. A side without one stays dark. Most of what is left is the second target with 4 samples, for how the bodies move, which is as large as the small picture. #1491 makes it smaller.

**On an Apple M5**, two runs of each in turns on a quiet machine, "Before" at 2797d133 and "Now" at c0d11814:

| Beside the picture | Before | Now |
|---|---|---|
| Nothing glows | 0.031 and 0.032 ms | 0.031 ms |
| 30 lamps at one side | 0.189 and 0.192 ms | 0.241 and 0.242 ms |
| 1,000 bodies, one is a lamp | 0.196 and 0.203 ms | 0.256 and 0.257 ms |
| 1,000 lamps at three sides | 1.07 ms | 1.17 ms |
| 1,000 lamps at many depths | 1.45 and 1.46 ms | 1.54 ms |
| 10,000 lamps at three sides | 12.6 and 12.7 ms | 13.5 and 13.7 ms |
| 10,000 at many depths | 22.4 ms | 23.0 and 23.1 ms |
| 1,000 sparks | 0.39 ms | 0.49 ms |
| 30 lamps and 1,000 dark sprites | 0.75 ms | 0.94 ms |
| 30 lamps behind a pane | 0.68 and 0.69 ms | 0.95 ms |
| The sun | 0.032 and 0.033 ms | 0.033 and 0.034 ms |

These are times of the passes of bloom, which can overlap on that GPU. The limits are for the RTX 2080 SUPER. The frame in which the first lamp comes takes 1.2 ms longer than the next one there, where it took 0.1 to 0.2.

**The memory grows.** The small picture now also has the places with their samples, the light of the last frames twice, and the light that bloom reads: 64 bytes more for each of its pixels, to 72 before. From the first light beside the picture on, it takes 80 MiB at 1080 lines, 146 MiB at 1440 and 321 MiB at 2160, where it took 42, 77 and 170. Three quarters of its pixels lie in the middle of the picture, where nothing reads them. Issue #1491 is about keeping only the band around the edge. A scene in which nothing glows at the edge takes none of it. The frame in which the first lamp comes takes 1.3 ms longer than the next one, where it took 1.05.

## Limits

- **1440 lines, and a narrow field of view.** Both have a test now. At 1440 lines and in a view of 15 degrees a lamp that has just left keeps 0.26 of its glow, where 0.3 to 0.4 are left at 540 and 1080 lines in a view of 60 degrees, and up to 8.1 % of the glow goes in one frame. It was the same before this change.
- **A lamp that is turned on beside the picture** needs about 17 frames for nine tenths of its glow, as the light of a frame counts 1/8.
- **Many small lamps** cost as much as before (#1492).
