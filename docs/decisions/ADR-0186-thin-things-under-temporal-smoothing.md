# ADR-0186: A still pixel remembers which sample places miss a thing

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-26 |
| Serves | [REQ-RND-021](../requirements/rendering/REQ-RND-021.md), criteria 9 to 11, issue #1398, tracker #1353 |
| Supersedes | In [ADR-0182](ADR-0182-true-brightness-beside-the-smoothed-picture.md): the limit "fine bright edges in the picture itself still flicker" |

## Context

- Temporal smoothing keeps old light only within limits, which it takes from the nine pixels around. That removes the light of things that are gone.
- A thing thinner than a pixel is missed by the samples of some frames. In those frames nothing around the pixel looks like it, so the limits cut its light out of the history. In the next frames it comes back. The edge flickers, although nothing moves.
- **Measured:** the flicker repeats exactly with the places of the samples, of which there were 16. The picture changes in the same way 16 frames later, with a correlation of 0.96 to 1.00.
- In a still street at night, four parts of 24 × 24 pixels changed by more than 0.5 of 255 per frame on average, the worst by 0.90.
- The limits of the work: no part above 0.5 while nothing moves, no trail, and 0.1 ms at 2560 × 1440 for all repairs of steadiness together, on an RTX 2080 SUPER.

## What others write

- The survey of [Yang, Liu and Salvi (2020)](http://behindthepixels.io/assets/files/TemporalAA.pdf) describes the cause (6.1) and the conflict: a wider limit "avoids the flickering", but may show trails, and the two aims "are often contradicting goals" (6.3).
- [Salvi (2016)](https://developer.download.nvidia.com/gameworks/events/GDC2016/msalvi_temporal_supersampling.pdf) shows the same flicker with nothing moving, and names more samples or filtering before the samples are taken.

That the flicker has the period of the sample places, and can be told from a change by it, is our own measurement and method.

## Decision

**Sample places.** A round still has 16 places, and each round has every place once. **New is the order, which changes from round to round:**

- The two frames of a pair change places at random, and so do the two pairs of a quarter.
- Quarters change places with the ones beside them: in one round the two in the middle, in the next the first two, the last two or both.

A place comes back after 5 to 27 frames. Each quarter stays spread over the whole pixel, as before.

**The memory.** A still pixel has one mark for each place: was the history past its limits when this place was last sampled? The history stays although it is past the limits if all of this is true:

1. **This place has a mark.** It was the same the last time.
2. **The marks have been right for 15 frames.** A mark is wrong if the history is more than three times as far out as the limits without one, or closer to the middle than 0.4 of them with one. Then the count starts again.
3. **The difference is clear:** at least 15 % of the brighter of the two, the history or what is around the pixel now.
4. **At most 14 of the 16 places have a mark.** With more, the light itself changes.

In the first 7 frames after a cut, a history inside its limits says nothing about a place: it is still like the frame that cut it. Such a frame changes neither the marks nor the count.

Pixels that move are cut as before, and so are pixels whose smoothed light is above white. Bloom has the true brightness of such light (ADR-0182). A pixel with marks averages 12 frames instead of 32, so that changed light reaches it sooner.

**Where the memory is.** 20 bits: in the last 7 of the 23 bits behind the point of red and blue in the history, and in the last 6 of green. There is no new texture and no new pass.

- **What the colours lose.** 16 or 17 bits behind the point are left, and they are rounded, not cut off. The picture itself has 10. The history feeds itself, so cutting off would make a colour settle up to a whole step too dark.
- **Colours without light.** A GPU may take a number that has nothing but these bits for 0. A colour of 0 is therefore stored as 1e-30, and its memory stays too. In the picture it is 0 again.
- **Filtered reads.** A pixel in motion mixes the history from 12 pixels. The memory changes each of them by less than 1/65,536 of its light, and the mixture has no memory that could be read. That cannot reach a still pixel: it takes its memory from the one stored pixel at its own place, as whole bits. A pixel that moves stores an empty memory.
- **A new history** has an empty memory: the first frame, a pause, a new size, and what comes from outside the picture.

## Why it is so

**The order changes, because with a fixed one, place and time are the same.** The first form of this change remembered in which of the last 16 frames the history was past the limits. A light that repeats after 2, 4, 8 or 16 frames looks exactly like a thing that is missed, and almost stopped blinking. With 17 places, a prime number, that was left for periods of 16.5 to 17.5 frames: 3.4 to 3.6 blinks a second at 60 frames a second, 1.8 at 30 and 8.5 at 144. When the order changes, only what the samples miss stays at its places.

**Quarters change places, because pairs alone are not enough.** If only the frames inside a quarter change places, a light that is on for 4 of 8 or for 8 of 16 frames, in step with the round, still meets the same places. A line of one pixel then had up to 30 % of its light left in the dark.

**The marks have to be right for 15 frames and the difference has to be clear, because light can come and go slowly.** On a smooth wall it puts the history past its narrow limits at almost every place. A rule that holds wherever there is a mark holds this light for about ten frames, and then lets it go in one jump (#1424). There, the history trails by a few percent. What the samples miss differs by far more.

**A mark is wrong only if it is clearly wrong,** because the history of a thin thing goes up and down a little with the order. With narrower bounds, two parts of the still street never became calm.

**What else changed with the order.** Every picture with temporal smoothing has the same samples as before, in another order, and differs a little. Two tests rested on the fixed order:

- The first frame after a pause is compared with the first frame of a new renderer. The test now takes a pause after which both have the same place.
- The veil of thin snow (REQ-RND-100) compared a frame in motion with a settled one 48 frames later. In a changing order these two differ by 0.7 % of the light also without any snow. The test now compares with the same frame of a renderer in which the snow does not move.

A lamp that is switched on can stay almost dark for up to two frames at some places, before this change and after it. That is #1416. The test of criterion 5 of REQ-RND-103 met a place where it does not happen, and now asks for the light from the third frame on.

## Options considered

The ways to change the order and the rule were first tried in a model of the pass: grey pixels with thin lines, 35 ways to blink from 16 starts, walls whose light rises and falls, and the real input of five parts of the street. What the model chose was then measured in the renderer.

| Way | Result |
|---|---|
| A fixed order of 16 or 17 places | Takes light that repeats with the round for a missed thing. 13 places do the same at 13, and a still picture is further from one with 16 samples |
| One mark for each place in a changing order, and hold wherever there is one | Blinks well. On the street of #1424 as many large steps as with 17 places |
| The same, and what is missed must always differ to the same side | Good on the walls. But where half of the samples hit a thin thing, the history is in between, and past the limits to both sides although nothing changes. Two parts of the still street stayed at 0.85 and 0.78 |
| No bound for a clear difference | With tolerant marks the walls jump, with strict ones thin things flicker. No bounds in between were good at both |
| Marks right for 8 frames | A lamp that is dark for one frame in 16 loses an eighth of the difference. Calm after about 60 frames, and not 90 |
| A wholly random order | A place can stay away for 31 frames. The glow of small lamps changed by 0.55 of 255 between two frames, where REQ-RND-103 allows 0.5 |
| A wider limit for thin things | Trails. The survey above describes that conflict |
| More samples, or filtering before sampling | Shading costs a multiple, or the picture is softer |
| A texture of its own for the memory | Leaves the colours all their bits, for 4 bytes more in each pixel to read and write |
| **All four rules above** | Chosen |

This holds for the years ahead because it depends only on the samples having a set of places that is known. It needs no learned model, no data from the scene and no special hardware. More places need more bits.

## Consequences

Apple M5 at 1920 × 1080 where nothing else is said.

**The still street:**

| | Before | Now |
|---|---|---|
| Parts above 0.5 of 255 | 4 | 0 |
| The worst part | 0.90 | 0.23 |
| The worst hundredth of the parts | 0.159 | 0.077 |
| Largest step of a part | 2.99 | 0.57 |

**The street of the measuring tool.** The column in the middle has 17 places without the memory, to tell the two changes apart:

| Walk | Jumps: before | Only 17 places | Now | Largest step, before and now | Parts above 0.5, before and now |
|---|---|---|---|---|---|
| Still | 0 | | 0 | 0.8, 0.4 | 0, 0 |
| Start | 753 | 733 | 845 | 239.8, 239.8 | 2491, 2492 |
| New scene | 723 | 755 | 954 | 239.7, 239.7 | 2497, 2498 |
| Turning | 10 | 8 | 8 | 58.8, 43.9 | 28, 28 |
| Camera set to another place | 3 | 8 | 8 | 4.1, 5.4 | 0, 0 |
| Walking along | 69 | | 69 | 235.1, 235.8 | 224, 223 |

**After a start and after a new scene there are more jumps,** by 12 and 32 %. The largest steps and the flicker are the same. The tool calls a step a jump if it is above a limit and four times the median of the frames around it, so more of the same steps stand out in a calmer picture. These steps are the bounced light, which arrives while the picture is already shown. That is repaired on its own under #1353.

**When the light changes,** thin edges are behind for the first frames and ahead later. Mean distance to the calm picture in steps of 255, at 36 bright wires of half a pixel over dark ground:

| Frames after the change | 1 | 4 | 8 | 16 | 32 |
|---|---|---|---|---|---|
| Sun goes out, before | 40.3 | 23.3 | 17.0 | 13.0 | 8.9 |
| Sun goes out, only 17 places | 40.7 | 21.2 | 16.0 | 12.7 | 8.4 |
| Sun goes out, now | 40.5 | **24.9** | **18.9** | 10.4 | 4.2 |
| Lamp goes on, before | 12.6 | 8.5 | 6.9 | 5.4 | 3.7 |
| Lamp goes on, only 17 places | 12.5 | 8.1 | 6.7 | 5.4 | 3.5 |
| Lamp goes on, now | **15.3** | **10.7** | **8.1** | 5.3 | 2.7 |

Frames until that mean is below 2:

| | Before | Now |
|---|---|---|
| Sun goes out | 144 | 60 |
| Sun falls to a tenth at once | 144 | 65 |
| Sun falls to a tenth over 60 frames | more than 150 | 128 |
| Lamp goes on | 70 | 43 |
| Lamp goes out | 144 | 14 |

Away from thin edges nothing changes.

**Time** of the smoothing at 2560 × 1440, medians of two runs. On the RTX that is a first form with 16 places, which does the same work:

| | Before | Now |
|---|---|---|
| RTX 2080 SUPER, first run | 0.786 and 0.786 ms | 0.792 and 0.794 ms |
| RTX 2080 SUPER, second run | 0.756 and 0.769 ms | 0.766 and 0.760 ms |
| Apple M5 | 2.26 and 2.28 ms | 2.15 and 2.16 ms |

On the RTX that is nothing the runs can tell apart. The M5 was slower than usual in that hour, for both. In a quieter one, with 16 places, it was 1.63 and 1.62 ms before and 1.56 and 1.56 ms after. Bloom takes as long as before.

## Limits

- **A thin edge above white still flickers.** Its light is cut as before.
- **In motion nothing changes.** Thin things in a moving picture flicker as before.
- **Thin edges are not exact for long after a change.** In four of the five changes above, fewer than 95 of 100 of their pixels were within 2 of 255 after 150 frames, and before in all five (#1403).
- While the sun fades over 60 frames, thin edges are behind the former result until the fade ends.
- **A light that repeats after exactly 17 frames** is taken for a thing that the samples miss ([above](#why-17-places)).
- The number of places is in the code (`SAMPLE_PLACES`) and in the shader. A test fails if only one is changed.
