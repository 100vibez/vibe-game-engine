# ADR-0193: Sprites, transparent bodies and the sun glow beside the picture too

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1538 on 2026-12-26 |
| Date | 2026-12-26 |
| Serves | [REQ-RND-111](../requirements/rendering/REQ-RND-111.md), issue #1442, tracker #1353 |
| Extends | [ADR-0187](ADR-0187-glow-of-what-is-beside-the-picture.md): what is in the small picture |
| Extended by | [ADR-0195](ADR-0195-glow-beside-the-picture-over-time.md): the smoothing over time, with which a square has no stairs |

## Context

- Bloom draws what glows just beside the picture into a small picture (ADR-0187), so that the glow of a lamp does not end at once at the edge. It held solid and masked bodies only. A sprite, a transparent body and the disc of the sun still took their glow with them: in a slow turn, parts of 24 × 24 pixels jumped by up to 142, 117 and 4.6 of 255.
- The goal is that of #1353: no jump above 2 of 255.
- What is seen through is mixed with what is behind it. So it cannot be drawn like a solid body, where the brightest one at a place counts.

## Decision

**A second pass over the solid bodies.** It draws the transparent bodies from back to front and then the sprites in their order, as the picture does. Each covers what is behind it by its cover. So a pane or a wall sprite before a lamp hides the same part of it beside the picture as in the picture.

**White is taken off last.** The small picture holds the light above white. A flame of many thin sprites is above white only together, and each alone would count as nothing. So the pass mixes the whole light with its cover in one target, and the brightness that the picture shows in a second one. Then the result is laid over the small picture of the solid bodies: once to cover it, and once to add the light above white, for each sample by itself. What bloom reads keeps its form, so the shader of bloom does not change.

**What is behind a solid lamp does not cover it.** The pass asks the depth of the solid bodies. Glowing ones are not in the depth of ADR-0187, so they are drawn into it before the pass, one pixel wider than they are drawn in the small picture. Without that pixel, the pixels at the rim of a lamp, which it fills only in part, were covered by a sprite behind it, and a lamp lost 9 % of its glow, and 5 % to a pane.

**Small ones are drawn wider**, at least 12 pixels of the picture, with the same light in all, and ask the depth of the solid bodies where they really are. This is the rule of ADR-0187.

**The sun is a disc at the far plane**, in the pass of the solid bodies, with the light that the shader of the sky gives it. It is 9 pixels wide at 1080 lines, so it is drawn wider too.

**Drawn only when needed.** The pass is there only when something glows in the band around the edge and something in the band is seen through. For sprites the processor knows a ball around each, its colour, and the highest exposure that the frame can have. A block of tiles has one ball. The camera asks for blocks of tiles as far out as the border reaches. The pipelines and the one new texture are made with the first frame that needs them.

There is no new setting and no change to a public type. With `edge` at 0 nothing of this is drawn.

## Options considered

1. **Let the light of these bodies fade inside the edge.** A trial for ADR-0187 did it. It still jumped by 84 to 87 with a sprite, and it made bright places that stand still darker at the edge. Not chosen.
2. **Draw them like solid bodies, the brightest one at each place.** No second pass, but a pane would not dim a lamp behind it, and thin sprites over each other would have no glow. Not chosen.
3. **A second pass with the true mixing.** Chosen.

## Result

The largest jump of a part of 24 × 24 pixels at 1920 × 1080, in steps of 255, by the tool `vibe-benchmark stability`: a turn of 3 degrees a second from four starting places a few tenths of a pixel apart, on an RTX 2080 SUPER, 26 December 2026.

| Light | Out, before | Out, now | In, before | In, now |
|---|---|---|---|---|
| Disc of the sun | 4.2 (3.8 to 4.6) | none | 3.5 (3.3 to 3.9) | none |
| Transparent body | 101 (84 to 117) | none | 99 (88 to 111) | none |
| Sprite, a square | 134 (130 to 142) | 2.5 (2.2 to 3.1) | 132 (122 to 141) | 1.6 (none to 3.6) |
| Solid square of the same size | not measured | 1.8 (none to 2.7) | not measured | 1.2 (none to 2.6) |

"None" is none above 2.

**What was not met: a square still jumped by up to 3.6.** The goal is none above 2. [ADR-0195](ADR-0195-glow-beside-the-picture-over-time.md) meets it. A solid square of the same size does nearly the same, up to 2.7, and a ball does not, whether it is solid or transparent. The upright side of a square crosses a whole column of samples at once, so its glow falls in stairs. This is the limit "Stairs in the fading" of ADR-0187, and issue #1522 has it. The same sprite in the middle of the picture has one jump of 2.0 in four walks. In the means, a walk without a jump counts as 0.

## The time and the memory

What the border adds to bloom at 2560 × 1440, the median of 200 frames, on an RTX 2080 SUPER at a clock of 1650 MHz. "30 lamps" are small solid ones at one side.

| Beside the picture | `edge` 0 | `edge` 6 | More |
|---|---|---|---|
| 30 lamps, nothing seen through | 0.153 ms | 0.255 ms | 0.102 |
| 1,000 sparks of 5 pixels | 0.154 ms | 0.413 ms | 0.260 |
| 30 lamps and 1,000 dark sprites | 0.154 ms | 0.391 ms | 0.238 |
| 30 lamps behind a pane over the whole picture | 0.152 ms | 0.434 ms | 0.282 |
| The sun alone | 0.131 ms | 0.178 ms | 0.047 |

So the second pass takes 0.14 to 0.18 ms, and only in frames that have a light beside the picture and something that is seen through. Solid lamps alone take as long as before.

The processor looks at the colour of each sprite only when bloom has a border: 0.06 ms for 10,000 sprites that are not brighter than white, in a development build. For 10,000 brighter ones it takes 0.5 ms, as each gets a ball. A first form made the balls in every frame, also without bloom, and is gone.

The one new texture has 4 samples of 2 bytes: 4.7 MiB at 1080 lines, 8.6 MiB at 1440 and 18.9 MiB at 2160. It is made when something that is seen through first comes into the band beside a light.

**On an Apple M5**, what the border adds to bloom, two runs on a quiet machine at 2797d133, before ADR-0195:

| Beside the picture | More |
|---|---|
| 30 lamps, nothing seen through | 0.19 ms |
| 1,000 sparks | 0.39 ms |
| 30 lamps and 1,000 dark sprites | 0.75 ms |
| 30 lamps behind a pane over the whole picture | 0.68 and 0.69 ms |
| The sun alone | 0.03 ms |

So the second pass takes about 0.5 ms there with a pane or with dark sprites beside lamps, three times as long as on the other card. ADR-0195 has the times since.

## Limits

- **The colour of thin glass.** In the picture, thin glass gives its colour to the light behind it. Beside the picture it dims a lamp by the mean brightness of that colour, and the lamp keeps its own.
- **Texts in the world** are not drawn beside the picture. The glow of a bright one ends at once at the edge.
- **A double-sided transparent body** may show its back before its front, as in the picture.
- **Squares had stairs**, until [ADR-0195](ADR-0195-glow-beside-the-picture-over-time.md).
- **Bright reflections** still leave at once (ADR-0187).

These are on the list of #1522.
