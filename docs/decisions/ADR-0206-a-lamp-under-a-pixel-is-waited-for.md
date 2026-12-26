# ADR-0206: A lamp under a pixel is waited for, and not taken for one that is off

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds it is the maintainer's acceptance |
| Date | 2026-12-26 |
| Serves | [REQ-RND-103](../requirements/rendering/REQ-RND-103.md), criteria 3, 11, 12 and 13; issue #1383, tracker #1353 |
| Supersedes | In [ADR-0182](ADR-0182-true-brightness-beside-the-smoothed-picture.md): the rule "never above the brightest of the nine pixels of this frame" for lamps under a pixel, what the alpha of the history holds, and the first and third limit |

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
| In motion, 8, 16 or 32 frames count, the more the longer a lamp is missed | With 64 for all, a lamp of 0.9 pixels has a third of its light in the turn. With the 6 of the picture, the glow of a rare one flickers |

This is our own method, and not one from a paper.

**Where it is kept.** Five bits: for how long the light is missed now (3), and for how long it may be (2). The number of frames in the alpha of the history had 16 bits and needs 8. The true brightness is now in the upper half of that number, so the largest number of some pixels is that of the brightest one, with what it has learnt.

## Consequences

**Light of the lamps** in the glow, in percent, as the mean and as the range of nine tenths of the frames. Apple M5, 1080 lines:

@LIGHT@

**A road at night** with eight lamps of 0.4 to 1 pixel before black, 1920 × 1080, with `vibe-benchmark stability`, in steps of 255:

@ROAD@

@STREET@

**Time** of the smoothing at 2560 × 1440, an artificial picture with bright points, medians of three runs each, taken in turn:

@TIME@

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

- **A lamp under a pixel that is turned off glows on:** @OFF@
- **A lamp of half a pixel in a fast turn** keeps @HALF@ of its light, and its glow is not steady. Most of its samples miss it before a pixel has learnt anything.
- **A small lamp that is turned on still needs time for its glow**, as in ADR-0182: a pixel remembers 64 frames.
- **The picture itself is as before.** The lamp's own pixels are still squeezed, so faint points are still lost there (17 of 21 were counted with smoothing).
- A lamp under a pixel that something hides glows on for the same time.
