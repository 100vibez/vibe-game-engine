# ADR-0205: Thin things come and go step by step under temporal smoothing

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1543 on 2026-12-26 |
| Date | 2026-12-26 |
| Serves | [REQ-RND-021](../requirements/rendering/REQ-RND-021.md), criteria 10, 12 and 13; issues #1478, #1403, #1476 and #1477, tracker #1353 |
| Supersedes | In [ADR-0186](ADR-0186-thin-things-under-temporal-smoothing.md): the second rule of the memory (the marks have been right for 15 frames, and any wrong one starts the count again), the size of the memory (20 bits), and the jump when the memory is turned off |

## Context

A still pixel remembers which of the 16 sample places miss a thin thing, and then holds its light (ADR-0186). Four things were left open. Each is measured here in the renderer, where some numbers before were from a model:

- **The light came at once** (#1477). About one to two seconds after a motion, many pixels at thin edges became brighter within a few frames.
- **It went at once** when a scene or a project turned the memory off (#1478).
- **A very slow drift ended the memory** (#1476). The thing moves to other sample places, one mark becomes wrong, and the count started again from 0.
- **No time was chosen** after which changed light has to be there (#1403).

## Decision

1. **What is held grows in seven equal steps,** one at every second sample place, about 14 frames in all. It starts when the marks can be trusted, and shrinks in the same steps when they cannot. What is not held is cut, as before.
2. **The marks are trusted from a count of 10.** The count still ends at 15. A mark that is wrong by a little takes 5 away. One that is wrong by more than 12 times the limits takes all: the light itself has changed.
3. **A frame that shows that a thing is gone still cuts its light at once,** whatever the count says. The tolerance costs no trail.
4. **When the memory is turned off, all that is held fades over 32 frames.** The pass counts them down. After them, a pixel remembers nothing.
5. **The memory has 23 bits:** 16 marks, 4 of the count, 3 of the steps. They are in the last 8 bits of red and blue in the history and the last 7 of green. 15 bits behind the point are left, and the picture has 10. A test holds the light of the history within half a step of the picture.
6. **Changed light is there after 128 frames,** two seconds at 60 frames a second: at wires of half a pixel, the mean of a round is within 1 of 255 of the settled picture, and 95 of 100 pixels are within 3.

There is no new texture, pass, setting, file format or public type.

## What it does

Apple M5, 960 × 540, 36 bright wires of half a pixel over dark ground. The other machine has its times below.

**After a motion of 1.7 pixels a frame.** The share of the pixels at the wires that become brighter within 16 frames, later than 40 frames after the end. Each pixel is taken as its mean over a round, from two starts:

| Brighter by more than | Before | Now | Without the memory |
|---|---|---|---|
| 10 of 255 | 7.6 to 7.9 % | 6.0 % | 3.3 % |
| 20 of 255 | 2.5 to 2.6 % | 0.2 % | 0.2 % |
| 30 of 255 | 0.3 to 0.4 % | 0.0 % | 0.0 % |
| Darker by more than 10 | 0.6 to 0.7 % | 1.3 % | 4.2 % |

The mean light of all wires rose slowly before too, by 4 of 255 over about 130 frames, with a largest step of 1.0 from one frame to the next, where it is 0.9 to 1.0 without the memory and 1.1 to 1.2 now. So it is single pixels that jumped, and not the wire as a whole.

**In a slow drift** of the camera, there and back. How much a pixel at the wires changes from one frame to the next, in steps of 255:

| Pixels a frame | 0 | 0.0005 | 0.001 | 0.002 | 0.005 | 0.01 | 0.02 | 0.05 |
|---|---|---|---|---|---|---|---|---|
| Without the memory | 2.33 | 2.32 | 2.32 | 2.33 | 2.36 | 2.42 | 2.52 | 3.46 |
| Before | 0.71 | 1.52 | 2.02 | 2.28 | 2.39 | 2.46 | 2.57 | 3.48 |
| Now | 0.87 | 1.25 | 1.74 | 2.05 | 2.31 | 2.40 | 2.50 | 3.46 |

**Flashes of one frame** that the picture does not show: 51 of 2,880, where it was 87. The flashes come every 16, 24 or 32 frames, lit and dark, from every start. A test holds this below 80. Of a light that is on for half of 32 frames, 0.03 is left in the dark at the worse of two starts, and the limit is 0.08.

**After a change of the light,** from three starts. The sun falls to a tenth or rises to ten times:

| Off by, of 255 | After 4 frames | After 64 | The mean of frames 129 to 144 | The same, 95 of 100 pixels are below |
|---|---|---|---|---|
| Before | 32.8 to 35.5 | 3.2 to 3.5 | 0.58 to 0.70 | 1.7 to 2.1 |
| Now | 33.7 to 35.3 | 3.3 to 3.7 | 0.74 to 0.90 | 1.8 to 2.4 |

So the chosen time was met before too. It is written down and tested now, and the steps make the picture a little less exact, by 0.1 to 0.2 of 255.

The measure in #1403, 95 of 100 pixels within 2 of 255 in a single frame, cannot be met: a settled picture is 2.8 to 3.2 away from its own mean at 5 of 100 of these pixels, because its samples differ from frame to frame. Without the memory it is 13 to 15.

## Options considered

| Way | Result |
|---|---|
| Hold all as soon as the marks are trusted (before) | The jumps above |
| A step at every fourth place | 0.2 % brighter by more than 20, and only 16 flashes lost. But the wires at rest change by 1.14 of 255 in a frame, and not by 0.87. The limit is 1.2 |
| Steps that halve what a frame takes away | A little calmer in a drift (1.18 and not 1.25 at 0.0005 pixels a frame), but 100 flashes are lost |
| A wrong mark takes 4 or 5 away, however wrong it is | A light that is on for half of 32 frames falls below the limits of criterion 11 |
| A wrong mark takes 3 away | No calmer in a drift beyond 0.05 to 0.08 of 255, and 59 flashes lost |
| Trust from a count of 7 | 15 % of a blinking light is left in the dark, where 8 % is allowed |

## Limits

- **At rest, wires flicker a little more than before:** 0.87 of 255 in a frame, and not 0.71. That is the price of the steps. Without the memory it is 2.33.
- **From about 0.005 pixels a frame on, a drift flickers as without the memory.** The marks then change faster than they can be learnt. A memory of places alone cannot follow a thing that moves: it would have to know where the thing is inside the pixel.
- **When a motion starts, the added light still goes at once** (#1477). A pixel in motion holds nothing.
- **A moving text is still brighter than one at rest** (#1464), by 7 % on average. The cause is known now. Without any history it is 4 %, so that much lies in the samples of a single frame and in how the text at rest is mixed. The other half comes from the sharp filter that reads the history in motion: before black, it goes below 0 beside a letter, that is cut to 0, and the letter gains light. With a plain filter between four pixels, the text is only 2 % brighter, but everything in motion becomes softer. So the filter needs a repair of its own.
- **Light that comes and goes on a wall makes the same steps as before** (#1424). In the street with the blinking lamp, from three starts, the largest step is 2.47 of 255 and 48 steps in 20 seconds are above 2, with this change and without it. The steps of what is held have no part in it. The cause is still to be found.

**Time** of the smoothing at 2560 × 1440 on an Apple M5, two medians each, taken in turn in one run. The limit for all repairs of steadiness together is 0.1 ms on an RTX 2080 SUPER:

| | Before | Now | RTX 2080 SUPER |
|---|---|---|---|
| At rest | 1.77, 1.77 ms | 1.75, 1.76 ms | 0.68 to 0.69 ms before and now |
| In motion | 1.52, 1.52 ms | 1.51, 1.52 ms | 0.67 to 0.68 ms before, 0.68 to 0.69 ms now |

The RTX 2080 SUPER had its clock at 1980 to 1995 MHz: 36 wires of half a pixel of 1440 lines, the commit before (8b2cb9de) and this change in turns, six rounds of 200 frames each, the motion 1.7 pixels a frame. The medians differ by less than 0.005 ms.

The numbers of #1523, which ADR-0186 did not have: on the RTX 2080 SUPER, the smoothing with the memory and without it differ by at most 0.011 ms at rest and 0.003 ms in motion.

## Correction

The memory of a pixel is in the last bits of its colours, and the history was read with these bits in the light. They only add. With one more bit for each colour, as this decision has it, a still pixel gained up to 0.1 % of its light over the frames that it keeps (#1571). The display does not show that, but in an even picture it was more than the whole error of the smoothing. A pixel now stores the number closest to its light among those that end in its memory, so the bits add nothing on average. That takes no time that can be measured: 1.38 ms before and after, at 2560 × 1440 on an Apple M5. Clearing the bits at each of the 12 reads gives the same picture, but takes 0.27 ms more.

The error of a still picture with smoothing, as a part of the error without (REQ-RND-021, criterion 1, at half size, Apple M5). The limit is 0.5:

| Scene | Before this decision | With it | Corrected | With a history that is not rounded and has no memory |
|---|---|---|---|---|
| `sun-metal` | 0.16 | 0.16 | 0.15 | 0.15 |
| `sun-plastic` | 0.14 | 0.15 | 0.14 | 0.14 |
| `point-light` | 0.17 | 0.18 | 0.15 | 0.16 |
| `occlusion-corner` | 0.28 | **2.18** | 0.24 | 0.22 |
| `occlusion-objects` | 0.19 | 0.43 | 0.18 | 0.17 |
