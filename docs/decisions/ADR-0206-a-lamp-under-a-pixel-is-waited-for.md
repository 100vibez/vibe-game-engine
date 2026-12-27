# ADR-0206: A lamp under a pixel is waited for, and not taken for one that is off

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1558 on 2026-12-26 |
| Date | 2026-12-26 |
| Serves | [REQ-RND-103](../requirements/rendering/REQ-RND-103.md), criteria 3, 9 and 11 to 14; issue #1383, tracker #1353 |
| Supersedes | In [ADR-0194](ADR-0194-true-brightness-of-lamps-in-motion.md): the limit "a lamp of one pixel still goes on and off". In [ADR-0182](ADR-0182-true-brightness-beside-the-smoothed-picture.md): the rule "never above the brightest of the nine pixels of this frame" for lamps under a pixel, what the alpha of the history holds, and the first and third limit |

## Context

Temporal smoothing keeps the true brightness of a pixel for bloom (ADR-0182). It is never above the brightest of the nine pixels around it in this frame, so that a lamp that goes off is out of the glow at once.

The samples of a frame are a pixel apart. A lamp smaller than that lies between them in some frames, and the rule then takes it for one that is off. Its light is cut, and climbs back by a 65th in each frame. A lamp of 0.7 pixels gave bloom 2 % of its light with a still camera, and one of 0.5 pixels nothing.

**The lamp of one pixel that lost half of its light in a turn was one of 0.9 pixels.** In the test it stands at the right, and the turn takes it up to 10 % farther away. A lamp that stays a pixel wide kept 89 %.

## Decision

**A pixel learns for how long a light can be missed.** A light that came back after some frames may be missed for as long again, for about 11 frames at most. While it is missed, its brightness stays. After that it fades by a fifth in each frame. A light that was never missed is off with its first miss, as before.

| Rule | Why |
|---|---|
| Only a light of which one single sample of the nine is bright teaches a pixel to wait | The samples are a pixel apart, so a lamp smaller than that never gets two. A larger lamp that blinks must not be waited for |
| A pixel waits only if the brightest old light around it is one that is missed now and then | The rim of a larger lamp is seen only sometimes too. When it waited, light trailed behind each lamp: 295 jumps in the walk along the street of the tool, where there are 32 without |
| It fades, and is not cut | Cut, a lamp of half a pixel makes its glow jump by 10.9 of 255 with a still camera |
| What was learnt is forgotten in steps, each after 7 frames in which more than one sample has the light | A round lamp of about a pixel gets two samples now and then. Forgotten at once, the fast turn has a jump of 15.7 of 255 |
| While a light is missed, the pixel keeps the hue of the lamp, as far as its light is glow | Bloom takes the colour of the glow from the picture, and in such a frame that is the colour of the dark behind the lamp. The glow of an orange lamp turned blue for a frame |
| In motion, 8, 16 or 32 frames count, the more the longer a lamp is missed | With 64 for all, a lamp of 0.9 pixels has a third of its light in the turn. With the 6 of the picture, the glow of a rare one flickers |

This is our own method, and not one from a paper.

**Where it is kept.** Six bits: for how long the light is missed now, or in how many frames more than one sample had it (4 for both, as only one of them can be at a time), and for how long it may be missed (2). The number of frames and the age of [ADR-0194](ADR-0194-true-brightness-of-lamps-in-motion.md) had 16 bits in the alpha of the history and need 10. The true brightness is now in the upper half of that number, so the largest number of some pixels is that of the brightest one, with what it has learnt.

**Together with ADR-0194.** A light is missed only if the look at the pixels two away does not find it either. In motion, the frames above take the place of the 15 of ADR-0194 for a lamp under a pixel. With 15 at least, the lamp of 0.9 pixels has 88 % of its light in the turn and not 90 %.

## Consequences

**Light of the lamps** in the glow, in percent, as the mean and as the range of nine tenths of the frames. Apple M5, 1080 lines:

| Lamp, in pixels | Still, before | Still, now | Fast turn, before | Fast turn, now | Slow turn, before | Slow turn, now |
|---|---|---|---|---|---|---|
| 1.4 | 96 (95 to 97) | 96 (95 to 97) | 100 (89 to 110) | 99 (89 to 110) | 100 (88 to 111) | 100 (88 to 111) |
| 1.0 | 100 | 100 | 102 (89 to 118) | 102 (89 to 118) | 105 (103 to 109) | 105 (103 to 109) |
| 0.7 | 1 (1 to 2) | 90 (83 to 95) | 9 (0 to 80) | 83 (65 to 105) | 14 (0 to 76) | 100 (43 to 133) |
| 0.5 | 0 (0 to 2) | 78 (69 to 87) | 1 (0 to 6) | 30 (4 to 78) | 11 (0 to 90) | 105 (32 to 172) |

"Before" is with ADR-0194, here and below.

**A road at night** with eight lamps of 0.4 to 1 pixel before black, 1920 × 1080, with `vibe-benchmark stability`, in steps of 255:

| Camera | Jumps, before | Jumps, now | Largest, before | Largest, now |
|---|---|---|---|---|
| Still | 0 | 0 | 1.1 | 0.8 |
| Driving ahead | 0 | 0 | 1.6 | 1.8 |
| Slow turn | 74 | 2 | 14.1 | 3.5 |
| Fast turn | 107 | 13 | 21.0 | 3.1 |

**The street of the tool**, whose lamps are larger, is as before: 0 jumps still and in the turn, 14 along the street and 6 after a change of the scene (7 before), with the same largest steps.

**Time** of the smoothing at 2560 × 1440, an artificial picture with bright points, medians of three runs each, taken in turn:

| Apple M5 | Before | Now |
|---|---|---|
| Still | 1.95 ms | 2.00 ms |
| Turning | 1.65 ms | 1.70 ms |

This adds 0.05 ms, with a still camera and while it turns, and ADR-0182 had added 0.02 ms. **Criterion 9 of REQ-RND-103 allowed 0.05 ms and now allows 0.1 ms.** The rules run only where a lamp under a pixel can be. What is left is the packing and the numbers that each pixel carries through the filter to find such places. Reading them again only at those places added 0.11 ms still and 0.44 ms turning.

| RTX 2080 SUPER | Before | Now |
|---|---|---|
| Still | 0.66 ms | 0.66 to 0.67 ms |
| Turning | 0.66 ms | 0.66 to 0.67 ms |

On this card it adds less than 0.01 ms: 1,200 lamps of 0.5 to 2.8 pixels, 100 times brighter than white, before black, at 2560 × 1440; the commit before (13308ee2) and this change in turns, six rounds of 200 frames each, the turn 0.0028 radians a frame. The clock of the card was 1980 MHz.

## Options considered

| Way | Result |
|---|---|
| Leave the limit of the brightest neighbour out | All lamps have their light, and one that is off still glows with 72 to 77 % of it after 8 frames |
| Keep half of the light in each frame that misses it | No better than before: 9 % for 0.7 pixels in the turn |
| Start the average anew for a light that has just come, so that a lamp that is turned on has 82 % of its glow after 8 frames | The glow of lamps around a pixel jumps by up to 12.8 of 255. Such a lamp is new again and again |
| Let only pixels wait that have a certain part of the brightest light around | No part works for both: with 3 % the rims of larger lamps still glow when they are off, with 10 % lamps lose more of their light |
| Order the pixels by swapped whole numbers | The same picture, but 0.16 ms more on an Apple M5 |
| Wait only for light above white | A lamp under a pixel then never teaches it: its average starts below white, and 0.7 pixels are at 1 % again |

## Limits

- **A lamp under a pixel that is turned off glows on:** of 0.7 pixels, 71 % is left in the next frame, 24 % after 8 frames, and less than 1 % after 40. A lamp of a pixel or more is off in the next frame, as before.
- **A lamp of half a pixel in a fast turn** keeps 30 % of its light, and its glow is not steady. Most of its samples miss it before a pixel has learnt anything.
- **A small lamp that is turned on still needs time for its glow**, as in ADR-0182: a pixel remembers 64 frames.
- **The picture itself is as before.** The lamp's own pixels are still squeezed, so faint points are still lost there (17 of 21 were counted with smoothing).
- **A little of the colour behind a lamp stays in its glow:** up to 5 % of the light of the lamp in the test of criterion 14, and without the rule for the hue up to 11 %, or all of it in single frames.
- **In the frames that miss a lamp**, the pixels around it have its hue in the picture too, at the brightness that they had anyway.
- A lamp under a pixel that something hides glows on for the same time.
