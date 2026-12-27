# ADR-0194: The true brightness of a moving lamp has a longer memory, with an age

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1553 on 2026-12-26 |
| Date | 2026-12-26 |
| Serves | [REQ-RND-112](../requirements/rendering/REQ-RND-112.md), issue #1496, tracker #1353 |
| Changed by | [ADR-0206](ADR-0206-a-lamp-under-a-pixel-is-waited-for.md): a lamp of one pixel no longer goes on and off |
| Changes | In [ADR-0182](ADR-0182-true-brightness-beside-the-smoothed-picture.md): how many frames the true brightness of a moving pixel remembers, and when its old light is cut |

## Context

- While the camera turned, parts of the street of the tool `vibe-benchmark stability` jumped: 12 times in 240 frames, by up to 30 to 59 of 255, on an Apple M5. With the glow of lamps beside the picture (ADR-0187), 5 to 8 jumps of 2.4 to 2.7 were left on an RTX 2080 SUPER. The goal of tracker #1353 is none above 2.
- Each effect was switched off in turn. Bounced light, mirrors, ambient occlusion, contact shadows and the shadows of the lamps made no difference. Without bloom, 1 to 3 jumps were left. So most of it was the glow.
- The jumps were in the glow of the bulbs at the far end of the street, 4 to 7 pixels wide. The light that bloom got from such a bulb changed by up to 4.5 % in one frame, and by about 1 % on average.

## The cause

Two rules of ADR-0182, and only together:

1. **A short memory.** The true brightness of a moving pixel remembered as many frames as its colour: at most 6, and fewer where the colour was cut at its limits. How many samples hit a bulb of 5 pixels differs from frame to frame, and too much of that came through.
2. **The cut.** Old light is never above the brightest sample of the nine pixels around. At the rim of a lamp, these can all miss it in one frame, though the lamp is two pixels away. Then the light there went at once and came back.

| Trial | Mean change in a frame, bulb of 4 pixels | Largest |
|---|---|---|
| Before | 1.1 to 1.2 % | 3.7 to 4.5 % |
| Memory of 32 frames alone | 0.8 to 0.9 % | 3.6 % |
| Without the cut alone | 1.0 to 1.1 % | 3.6 to 4.5 % |
| Both | 0.2 % | 1.2 to 1.3 % |

## Decision

**The true brightness of a moving pixel remembers 15 frames.** The colour of the picture keeps its 6, so the picture itself does not change.

**A look at the 16 pixels that are two away, before old light is cut.** It is made only where the old light is brighter than all nine pixels around. A pixel counts there only if it moves as this one does, within a quarter of a pixel in a frame. Otherwise what the history has here is not its light.

**The true brightness has an age.** Each pixel counts the frames that are in its mean, up to 15, and what is cut counts less from then on. So a lamp that begins again has a true mean, and does not need 15 frames to be seen. The age lies in the number that holds the frames of the pixel, which has room for it: no texture and no memory more.

## Options considered

- **The longer memory alone.** The jumps stay, and a lamp of 2 pixels loses a third of its light. Not chosen.
- **No cut at all in motion.** A lamp that something hides would glow on.
- **Let the light that a frame misses fade by 10 % a frame.** A lamp of one pixel then keeps 90 % of its light in a turn, where it has 43 % now (#1383). But when the camera goes aside, a lamp leaves its light on the wall behind it, and gives up to 6 times its light. Not chosen in this form.
- **The look at the 16 pixels without their motion.** It leaves light on the wall too, up to 1.65 times.
- **Another weight for the memory of a pixel that has little light, in place of an age.** A lamp of 1.4 pixels then gives up to 1.17 of its light, or one of one pixel less than before.

## Result

The street of the tool, 1920 × 1080, RTX 2080 SUPER, steps of 255. The turns are from eight starts, one frame apart, and the others from four:

| Walk | Jumps, before | Now | Largest, before | Now |
|---|---|---|---|---|
| Turn, 5 degrees a second | 5 to 8 | none | 2.4 to 2.7 | none |
| The same backwards | 5 to 9 | none | 2.2 to 2.7 | none |
| 3 degrees a second | 3 to 8 | 0 to 2 | 2.1 to 2.5 | 2.2 |
| 20 degrees a second | 9 to 15 | 6 | 3.3 to 3.8 | 3.2 to 3.6 |
| Along the street, 1.4 m a second | 16 to 25 | 3 or 4 | 3.0 to 4.0 | 2.8 to 3.9 |
| Still, and from a start, one walk each | none | none | none | none |

What is left:

- **At 20 degrees a second**, the upper edge of the picture, where bright roofs and walls come in.
- **Along the street**, a lit house wall that passes the right edge. ADR-0187 has it: it is no lamp, and jumps without a glow too.

The part of its light that a lamp gives to bloom, in a turn of 1.3 pixels a frame:

| Width of the lamp | Before | Now | Largest change in a frame, before | Now |
|---|---|---|---|---|
| 2.8 pixels | 0.97 | 1.00 | 0.12 | 0.07 |
| 2 pixels | 0.93 | 1.00 | 0.11 | 0.06 |
| 1.4 pixels | 0.95 | 1.08 | 0.33 | 0.18 |
| 1 pixel | 0.42 | 0.43 | 1.12 | 1.09 |

**The time** of the smoothing at 2560 × 1440 on the RTX 2080 SUPER, the median of 200 frames in two runs: with 4 small lamps 0.66 to 0.67 ms, as before, and with 1,000 it is 0.68 ms, where it was 0.66 to 0.67. That is at most 0.02 ms more. No memory is added.

**On an Apple M5**, the median of 200 frames, three runs of each version in turns that agree within 0.002 ms: 1.30 ms before and 1.31 ms now with 4 small lamps, and 1.29 and 1.33 ms with 1,000. That is at most 0.04 ms more, within the 0.05 ms that REQ-RND-112 allows on the other card. The place in this shader that is slow there (ADR-0182) is not made worse. A first number of about 0.2 ms, read while the change was written, does not show.

## Limits

- **A lamp of one pixel still goes on and off in the glow** while the camera turns (#1383). In some frames no sample hits it, and nothing in the frame then says that it is there. The fade above would keep it where the camera only turns.
- **A lamp gives up to 15 % too much light** when the camera goes aside slowly before a far wall, by 0.3 pixels of the lamp in a frame.
