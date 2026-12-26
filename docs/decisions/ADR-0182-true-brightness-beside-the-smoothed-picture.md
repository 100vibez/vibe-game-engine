# ADR-0182: Smoothing keeps the true brightness of a pixel beside the picture, for bloom

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1371 on 2026-12-25 |
| Changed by | [ADR-0206](ADR-0206-a-lamp-under-a-pixel-is-waited-for.md): lamps under a pixel are waited for, what the alpha of the history holds, and the first and third limit |
| Date | 2026-12-25 |
| Serves | [REQ-RND-103](../requirements/rendering/REQ-RND-103.md), issue #1338, tracker #1353 |
| Supersedes | In [ADR-0177](ADR-0177-bloom-of-a-scene.md): the limit "the smoothing itself takes light from small lamps" |

## Context

- Temporal smoothing averages squeezed light, `light / (1 + brightest channel)`. A few very bright samples then do not outweigh all others, and edges look right on the display. The price is light: the average of 100 and 0 comes out as about 1.
- Balls of 12 cm, 100 times white, seen from 10, 20, 30 and 40 m at 1080 lines (11 to 3 pixels wide) kept 73, 50, 30 and 12 % of their light, and 72, 42, 19 and 4 % in a slow pan.
- The loss changes with the samples of each frame. In a still street at night, 104 parts of the picture jumped by more than 0.5 of 255 between two frames, the worst by 13. The part that jumped was the glow of the lamps.
- The limits were set before the work: 0.5 of 255 for a jump, 90 % of the light, no trail, and 0.1 ms at 2560 × 1440 for all repairs of steadiness together.

## What others write

- The survey of [Yang, Liu and Salvi (2020)](http://behindthepixels.io/assets/files/TemporalAA.pdf) describes both sides. The squeezed weights are there because an average before tone mapping leaves edges rough (3.3.1). A thin thing that some frames miss is taken out of the history by the limit to the neighbours, which gives "biased results" (6.1). Relaxing that limit "avoids the flickering", but may show trails, and the two aims "are often contradicting goals" (6.3).
- [Salvi (2016)](https://developer.download.nvidia.com/gameworks/events/GDC2016/msalvi_temporal_supersampling.pdf) shows the same flicker of thin things and of light with nothing moving, and names more samples or filtering before the samples are taken.
- [Karis (2013)](https://graphicrants.blogspot.com/2013/12/tone-mapping.html) gives the weight `1 / (1 + luminance)` against single bright samples.

None of them names what the weights cost a small lamp. That is our measurement.

## Options considered

All ways were measured on the lamps above, two streets at night and the tests of the renderer.

| Way | Result |
|---|---|
| Squeeze less, `light / (1 + light / 16)` or `/ 64` | The lamp at 40 m keeps 36 or 64 % in the pan. Bright edges get rough again: the worst thousandth is off by 215 to 245 of 255 instead of 154 |
| Hold what the limit takes away, and let it fade | A lamp that is off glows for 8 frames, and 36 to 104 % of its light trails behind one that moves |
| Hold it in the picture where a pixel has flickered before, first form | A bar in motion is 0.57 pixels off (limit 0.25), and a thin line is 8.5 % too bright (limit 8) |
| The same, second form | Falling snow leaves 27 % of its light where no flake is (limit 3) |
| **Leave the picture as it is, and keep the true brightness beside it for bloom** | Chosen |

The first four change the picture, and each one trades a flicker for a trail. The chosen one does not have to: the picture and the glow need different averages. For the picture, a bright sample must not win. For the glow, light must not get lost.

This is why we think that it is right for the years ahead. It needs no learned model and no special hardware. The glow stays physical when displays show more light than today. And a smoothing that replaces this one can hand over the same number.

## Decision

**What is kept.** The brightest channel of each pixel, averaged with the same weights for the samples but not squeezed. It is packed with the frame count into the alpha of the history, as two 16-bit floats, rounded by hand because WebGPU leaves open how the packing rounds. There is no new texture and no new pass.

**What bloom gets.** The alpha of the result holds what the true brightness has more than the picture. The first level of bloom makes the light of the pixel that much stronger, in its own colour. Below 2 % of the brightness the difference is noise and left out, from 4 % on all of it counts, and it grows without a step between them. No other pass reads this alpha: only the step to the size of the display and the two passes that measure the exposure lie between the smoothing and bloom.

**Rules of the average:**

| Rule | Why |
|---|---|
| Never above the brightest of the nine pixels of this frame. Since [ADR-0194](ADR-0194-true-brightness-of-lamps-in-motion.md), 16 more pixels count that move with it | A lamp that is off, hidden or gone is out of the glow with the next frame |
| At most 16 times the brightest old pixel around, or the picture | A sparkle of one frame does not glow. Without this rule, 363 of a sparkle of 4000 reach bloom |
| Without a former place in the picture, as the picture shows it | A turning camera has such pixels at its leading edge in every frame. Until #1384 all light counted there, and 3999 of a sparkle of 4000 reached bloom. With the limit of 16 times it is 101, and now less than 40. In the first frame of a picture all light still counts, so that a new picture has its glow at once |
| Never below the picture | A lamp that is turned on glows at once. Without this rule, the largest lamp starts at 1 % where the picture shows 60 % |
| 64 frames for a still pixel, the frames of the picture for one that moves. Since [ADR-0194](ADR-0194-true-brightness-of-lamps-in-motion.md), 15 for one that moves | With 32, the glow beside small lamps jumps by 0.9 of 255. A long memory in motion takes light from a lamp of one pixel |
| Read with the sharp filter of the picture | Mixed from four pixels, the light spreads in motion and the first rule cuts it off: a lamp of two pixels keeps 83 % instead of 98 % |

## Consequences

**Light of the lamps** in the glow, Apple M5, 1080 lines, in percent:

| | 10 m | 20 m | 30 m | 40 m |
|---|---|---|---|---|
| Still, before | 73 | 50 | 30 | 12 |
| Still, now | 100 | 101 | 103 | 96 |
| Slow pan, before | 72 | 42 | 19 | 4 |
| Slow pan, now | 104 | 101 | 101 | 97 |

**Two streets at night**, Apple M5, 1080 lines. Changes from one frame to the next that nothing in the scene explains, in steps of 255, for parts of 24 × 24 pixels:

| | Parts above 0.5 on average | | Jumps | | Largest step | |
|---|---|---|---|---|---|---|
| | before | now | before | now | before | now |
| Street of the tool, still | 104 | 0 | 73 | 0 | 13.1 | 0.8 |
| Turning | 214 | 28 | 168 | 10 | 203 | 59 |
| Walking along | 322 | 224 | 336 | 66 | 187 | 235 |
| Second street, still, two places | 27, 27 | 4, 5 | 43, 6 | 1, 6 | 17.0, 8.8 | 3.0, 2.7 |
| Slow walk, 0.24 m/s | 73 | 24 | 144 | 75 | 19.9 | 8.9 |
| Slow turn, 1.7 degrees a second | 54 | 17 | 93 | 62 | 12.4 | 8.9 |

The street of the tool on an RTX 2080 SUPER:

| | Parts above 0.5 on average | | Jumps | | Largest step | | Largest step of the whole picture | |
|---|---|---|---|---|---|---|---|---|
| | before | now | before | now | before | now | before | now |
| Still | 92 | 0 | 66 | 0 | 12.3 | 0.8 | 0.11 | 0.02 |
| Turning | 211 | 28 | 174 | 11 | 201.9 | 59.1 | 0.29 | 0.23 |
| Walking along | 317 | 224 | 347 | 70 | 184.3 | 235.0 | 0.47 | 0.57 |

These runs came before the corrections of #1384. With them the M5 gives the same parts and steps, and 69 jumps instead of 66 along the street.

**One thing gets worse:** the largest step in the walk along the street, and with it that of the whole picture. It is at the upper edge of the picture. By its place it is the glow of a lamp that leaves the picture (#1362), which is brighter now. That is not proved. Away from the edges, the largest jump there falls from 24.9 to 3.1 on the RTX. What is left in the second street when nothing moves are fine bright edges in the picture itself.

**Time** of the smoothing at 2560 × 1440. An artificial picture with bright points, 24 passes in a row, median of the rounds by the clock:

| | Apple M5 | RTX 2080 SUPER |
|---|---|---|
| Before | 2.56 ms | 0.89 and 0.90 ms |
| With the loops written out (below) | 1.59 ms | 0.81 and 0.82 ms |
| With the repair | 1.61 ms | 0.79 and 0.79 ms |

Two runs on the RTX. Bloom takes as long as before on both. The corrections of #1384 came after these runs and cost nothing that can be measured: 1.58 ms with and without them on the M5, and on the RTX 0.81 ms with and without them in one run, 0.79 ms in another.

**The loops are written out.** The nine neighbours and the filter of the history were loops. The history read 20 pixels for 12 different ones, and took its places from an array with an index that changes. Written out, the pass is 1 ms faster on the M5. The picture differs a little, and is more exact: the old filter turned the place of a pixel into a part of the picture and back, which put it up to 0.00024 pixels beside the pixel at a width of 1920. A still light of 3000 beside a dark pixel changed by 7.7 % through that. Now a still pixel reads its own history and nothing else, and a test holds it. One more thing differs: the limit against overshoot is now the brightest of the 12 pixels that the filter weighs. It was the brightest of 16, four of them without weight, so beside a bright pixel the filter is now cut lower.

**A cost that hung on one line.** The first form of the repair took 0.37 ms on the M5, and nothing measurable on the RTX. Taking it apart:

- The time went away with the rule of the brightest neighbour, and not with the packing, the rule for sparkles or the light for bloom.
- It was not the operation: the same rule on whole numbers cost the same. It was not the order in which the pixels are read. It was there for every picture that we tried, and smaller for a uniform one (0.10 ms).
- It depended on **where** the gathered value is first used. The brightest neighbour is gathered over the nine pixels. Used only after the history has been read, the pass takes 1.92 ms. Used once before the early return as well, for a limit that changes nothing, it takes 1.59 ms.
- A test of this from the other side: without the early return, the average brightness too is first used after the history, and the pass gets slow even without the rule. The smoothing of before stays fast without that return.

So the compiler for this GPU makes a slower program when such a value has to wait for the history. We do not see that program, so what it does differently is not known. The early use stays, with a comment in the shader.

## Limits

- **A lamp of one pixel keeps half of its light while the camera turns** (#1383): 49 % as the mean over all 16 places of the samples, 20 to 70 % at single ones, and nothing in some frames. At the one place where both were measured, it is 43 % with the rule for sparkles and 72 % without it.
- **The glow is not steady in each frame of a turn.** [ADR-0194](ADR-0194-true-brightness-of-lamps-in-motion.md) makes it steadier, and has the numbers of now. Before it, lamps of 1.4 to 2.8 pixels have 94 to 98 % of their light on average, and between 70 and 132 % in single frames.
- **A lamp smaller than a pixel keeps almost nothing** (#1383), still or in motion. In some frames no sample hits it, and the first rule then takes it for a lamp that is off. It is as weak as before this change.
- **A small lamp that is turned on needs time for its full glow**, because a still pixel remembers 64 frames. Lamps of 1 to 2.8 pixels have 41 to 63 % of it after 60 frames and 82 to 92 % after 180. A lamp that something hides for a single frame, such as a snowflake, starts again in the same way: 49 to 68 % and 83 to 93 %. How that looks in falling snow is not measured. The glow is never weaker than before this change, but a lamp that blinks fast does not get all of its light into it.
- Fine bright edges in the picture itself still flicker, because the limit of the history cuts them. That is not the glow, and is the next step of #1353.
- **A lamp that enters the picture while the camera turns is dim for its first frames.** That is the price of the rule for a pixel without a former place. Lamps of 1 to 2 pixels give 5 to 30 % of their light in the first frame in which they are whole in the picture, 27 to 60 % in the second, 66 to 86 % in the fourth and 86 % or more in the sixth, at 1.3 to 14 pixels a frame (Apple M5, mean of eight places of the samples). At 60 frames a second that is a tenth of a second. Without the rule they have all of it at once, and so has a sparkle.
- The light that is added has the colour of the smoothed pixel. A red lamp of one pixel before a white wall glows whitish.
- Beside another bright thing, the brightness of a lamp that goes out is not cut off, and fades over about a second.
- The alpha of the picture is taken between the smoothing and bloom. A later pass there must hand it on and not write it. A test guards this for the step to the size of the display.
- The glow of a lamp still goes out when the lamp leaves the picture (#1362).

## Amendment of 2026-12-27 (issue #1516): the flicker of the glow is measured before the rounding

The limit of 0.5 of 255 for a jump of the glow of still lamps was read from the rounded picture, over 16 frames. That reading depends on where the 16 frames end, so the test passed without a margin and would have failed over 64 frames on one driver.

The largest change of a part of 8 × 8 pixels from one frame to the next, of 255, in each span of 16 frames after the 64 of the start (the lowest and the highest of 16 spans, 256 frames). The numbers are with the change of [ADR-0206](ADR-0206-a-lamp-under-a-pixel-is-waited-for.md) in; before it, those before the rounding were within 0.01 of these:

| | Before the rounding | Rounded, without noise |
|---|---|---|
| RTX 2080 SUPER | 0.419 to 0.465 | 0.375 to 0.594 |
| Software driver | 0.419 to 0.450 | 0.406 to 0.578 |

- **The glow changes by 0.42 to 0.47 of a step, and that does not move with the span.** The part is beside a lamp, where the glow stands at 42 of 255: about 2 % of its light. The mean change over all 8024 parts is under 0.002 of a step.
- **The rounding adds up to 0.16 to the reading of a span and takes up to 0.06 away.** A part that is flat stands, as a whole, between the same two steps: a small change of its light turns all of its 64 pixels or none.
- **The measure is now the picture before the rounding, over 64 frames, with the limit as it was.** Since [ADR-0188](ADR-0188-noise-before-the-rounding.md) keeps the picture as light where a pass follows tone mapping, a feature of a game after tone mapping reads it. The test adds such a feature, which hands the picture on unchanged, through the public interface. With it the picture is rounded by the last pass, after the feature.
- **Not decided here:** whether a change of 2 % of the light beside a lamp of one to three pixels is seen. If it is, the glow has to become steadier, not the limit larger: that belongs to the lamps in motion (#1383).

